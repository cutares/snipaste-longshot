use std::{sync::{Arc,Mutex,mpsc::{self,TrySendError},atomic::{AtomicBool,Ordering}},thread::{self,JoinHandle},time::{Duration,Instant}};
use snipaste_longshot::{Capture,Preview,Rect,Update};
use crate::win::ScreenGrabber;

#[derive(Clone)]
pub struct View {
    pub preview:Arc<Preview>,
    pub width:u32,
    pub height:usize,
    pub gap:bool,
    pub gap_since:Option<Instant>,
    pub limit:bool,
    pub revision:u64,
    pub last_change:Instant,
    pub error:Option<String>,
}
pub struct Worker {
    stop:Arc<AtomicBool>,
    paused:Arc<AtomicBool>,
    capture:Arc<Mutex<Capture>>,
    view:Arc<Mutex<View>>,
    threads:Vec<JoinHandle<()>>,
}
impl Worker {
    pub fn start(region:Rect,first:Vec<u8>,preview_width:u32)->Result<Self,String>{
        let mut capture=Capture::new(region.w,region.h)?;
        capture.push(&first)?;
        let view=Arc::new(Mutex::new(View{preview:Arc::new(capture.preview(preview_width)),width:region.w,height:capture.height(),gap:false,gap_since:None,limit:false,revision:1,last_change:Instant::now(),error:None}));
        let capture=Arc::new(Mutex::new(capture));
        let stop=Arc::new(AtomicBool::new(false));
        let paused=Arc::new(AtomicBool::new(false));
        // Keep the queue bounded to ~24 MiB (plus one in flight), even for large displays.
        let capacity=(24*1024*1024/first.len().max(1)).clamp(1,5);
        let (tx,rx)=mpsc::sync_channel::<Vec<u8>>(capacity);
        let (s,p,v)=(stop.clone(),paused.clone(),view.clone());
        let producer=thread::spawn(move||{
            let mut grab=match ScreenGrabber::new(region){Ok(g)=>g,Err(e)=>{if let Ok(mut v)=v.lock(){v.error=Some(e);v.gap=true;v.gap_since.get_or_insert_with(Instant::now);v.revision+=1;}return}};
            let mut last=first;let mut was_paused=false;
            while !s.load(Ordering::Relaxed){
                if p.load(Ordering::Relaxed){was_paused=true;thread::sleep(Duration::from_millis(30));continue}
                if was_paused{last.clear();was_paused=false;}
                let now=Instant::now();
                match grab.grab(){
                    Ok(frame) if frame!=last=>{
                        // When overloaded retain earlier queued frames, then retry the newest.
                        match tx.try_send(frame.clone()){
                            Ok(())=>last=frame,
                            Err(TrySendError::Full(_))=>{},
                            Err(TrySendError::Disconnected(_))=>break,
                        }
                    },Ok(_)=>{},
                    Err(e)=>{if let Ok(mut v)=v.lock(){v.error=Some(e);v.gap=true;v.gap_since.get_or_insert_with(Instant::now);v.revision+=1;}thread::sleep(Duration::from_millis(100));}
                }
                thread::sleep(Duration::from_millis(25).saturating_sub(now.elapsed()));
            }
        });
        let (s,p,v,c)=(stop.clone(),paused.clone(),view.clone(),capture.clone());
        let consumer=thread::spawn(move||{
            let mut last_preview=Instant::now();
            let mut dirty=false;
            while !s.load(Ordering::Relaxed){
                let frame=match rx.recv_timeout(Duration::from_millis(35)){
                    Ok(f)=>Some(f),
                    Err(mpsc::RecvTimeoutError::Timeout)=>None,
                    Err(mpsc::RecvTimeoutError::Disconnected)=>break,
                };
                if p.load(Ordering::Relaxed){continue}
                if let Ok(mut c)=c.lock(){
                    if p.load(Ordering::Acquire){continue}
                    if let Some(f)=frame{
                        let result=c.push(&f);
                        if let Ok(mut v)=v.lock(){
                            v.height=c.height();
                            match result {
                                Ok(Update::New)|Ok(Update::Same)=>{v.gap=false;v.gap_since=None;v.error=None;v.last_change=Instant::now();dirty=true;},
                                Ok(Update::NoOverlap)=>{v.gap=true;v.gap_since.get_or_insert_with(Instant::now);v.last_change=Instant::now();},
                                Ok(Update::Limit)=>{v.limit=true;},
                                Err(e)=>{v.gap=true;v.gap_since.get_or_insert_with(Instant::now);v.error=Some(e);},
                            }
                            v.revision+=1;
                        }
                    }
                    // Preview reads only bounded sampled rows from the stitched segments.
                    if dirty&&last_preview.elapsed()>=Duration::from_millis(90){
                        let thumbnail=Arc::new(c.preview(preview_width));
                        if let Ok(mut v)=v.lock(){v.preview=thumbnail;v.revision+=1;}
                        dirty=false;last_preview=Instant::now();
                    }
                }
            }
        });
        Ok(Self{stop,paused,capture,view,threads:vec![producer,consumer]})
    }
    pub fn view(&self)->View{self.view.lock().expect("view lock poisoned").clone()}
    pub fn freeze(&self){self.paused.store(true,Ordering::Release);drop(self.capture.lock());}
    pub fn resume(&self){self.paused.store(false,Ordering::Release);}
    pub fn image(&self)->Result<(u32,u32,Vec<u8>),String>{
        let c=self.capture.lock().map_err(|_|"截图线程异常")?;
        if c.height()==0{return Err("没有可导出的截图".into())}
        Ok((c.width(),c.height() as u32,c.pixels()))
    }
}
impl Drop for Worker{fn drop(&mut self){self.stop.store(true,Ordering::Release);for t in self.threads.drain(..){let _=t.join();}}}

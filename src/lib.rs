use longstitch::{error::StitchError, session::StitchSession};

pub const FRAME_PIXELS: u64 = 16_000_000;
pub const RESULT_PIXELS: u64 = 40_000_000;
pub const RESULT_HEIGHT: usize = 30_000;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect { pub x: i32, pub y: i32, pub w: u32, pub h: u32 }
impl Rect {
    pub fn right(self)->i64 { self.x as i64 + self.w as i64 }
    pub fn bottom(self)->i64 { self.y as i64 + self.h as i64 }
}
pub fn selection(a:(i32,i32), b:(i32,i32), bounds:Rect)->Option<Rect>{
    let (x,y)=(a.0.min(b.0),a.1.min(b.1));
    let (r,d)=(a.0.max(b.0),a.1.max(b.1));
    let (w,h)=(r as i64-x as i64,d as i64-y as i64);
    if x<bounds.x || y<bounds.y || r as i64>bounds.right() || d as i64>bounds.bottom()
       || w<80 || h<80 || (w as u64)*(h as u64)>FRAME_PIXELS {return None}
    Some(Rect{x,y,w:w as u32,h:h as u32})
}
fn len(w:u32,h:u32,cap:u64)->Result<usize,String>{
    let n=u64::from(w)*u64::from(h);
    if n==0||n>cap||w>i32::MAX as u32||h>i32::MAX as u32{return Err("图像尺寸超出安全范围".into())}
    Ok((n*4) as usize)
}
/// Windows CF_DIB: 40-byte BITMAPINFOHEADER, followed by bottom-up opaque BGRA.
pub fn dib(w:u32,h:u32,pixels:&[u8])->Result<Vec<u8>,String>{
    let n=len(w,h,RESULT_PIXELS)?;
    if pixels.len()!=n{return Err("像素长度不正确".into())}
    let mut out=Vec::with_capacity(n+40);
    out.extend(40u32.to_le_bytes());out.extend((w as i32).to_le_bytes());out.extend((h as i32).to_le_bytes());
    out.extend(1u16.to_le_bytes());out.extend(32u16.to_le_bytes());out.extend(0u32.to_le_bytes());
    out.extend((n as u32).to_le_bytes());out.extend([0u8;16]);
    for row in pixels.chunks_exact(w as usize*4).rev(){out.extend(row)}
    Ok(out)
}
pub struct Capture { inner:StitchSession, w:u32,h:u32, frame_len:usize,last:Vec<u8> }
#[derive(Debug,PartialEq,Eq)]
pub enum Update { New, Same, NoOverlap, Limit }
impl Capture {
    pub fn new(w:u32,h:u32)->Result<Self,String>{
        let n=len(w,h,FRAME_PIXELS)?;
        if w<80||h<80{return Err("选区至少 80 × 80 像素".into())}
        Ok(Self {inner:StitchSession::new(w,h,0,0,0.25).map_err(|e|e.to_string())?,w,h,frame_len:n,last:Vec::new()})
    }
    pub fn push(&mut self,frame:&[u8])->Result<Update,String>{
        if frame.len()!=self.frame_len{return Err("帧尺寸不正确".into())}
        if self.last==frame{return Ok(Update::Same)}
        if self.height()+self.h as usize>RESULT_HEIGHT ||
           (self.height() as u64+self.h as u64)*self.w as u64>RESULT_PIXELS{return Ok(Update::Limit)}
        let before=self.height();
        match self.inner.push_bgra(frame,None,0.0,0.0,false){
            Ok(_)=>{self.last.clear();self.last.extend_from_slice(frame);Ok(if self.height()!=before {Update::New}else{Update::Same})}
            Err(StitchError::NoOverlap)=>Ok(Update::NoOverlap),
            Err(e)=>Err(e.to_string()),
        }
    }
    pub fn height(&self)->usize{self.inner.height()}
    pub fn width(&self)->u32{self.w}
    pub fn pixels(&self)->Vec<u8>{self.inner.export_bgra()}
}
/// Places a compact UI outside the capture and within a real monitor work area.
pub fn bar_position(r:Rect,b:Rect,w:u32,h:u32)->Option<(i32,i32)>{
    let (bl,bt,br,bb)=(b.x as i64,b.y as i64,b.right(),b.bottom());
    let (wi,hi)=(w as i64,h as i64);
    if w==0||h==0||br-bl<wi||bb-bt<hi{return None}
    let x=(r.x as i64).clamp(bl,br-wi);let y=(r.y as i64).clamp(bt,bb-hi);
    let (l,t,rr,d)=(r.x as i64,r.y as i64,r.right(),r.bottom());
    for (cx,cy) in [(x,t-hi-8),(x,d+8),(l-wi-8,y),(rr+8,y),(bl,bt),(br-wi,bt),(bl,bb-hi),(br-wi,bb-hi)]{
        if cx>=bl&&cy>=bt&&cx+wi<=br&&cy+hi<=bb&&(cx+wi<=l||cx>=rr||cy+hi<=t||cy>=d){
            return Some((i32::try_from(cx).ok()?,i32::try_from(cy).ok()?))
        }
    }None
}

#[derive(Debug,Clone)]
pub struct Preview {pub w:u32,pub h:u32,pub pixels:Vec<u8>}
impl Capture {
    pub fn preview(&self,max_width:u32)->Preview{
        let (w,h,pixels)=self.inner.preview_bgra(max_width); Preview{w,h,pixels}
    }
}
#[derive(Debug,PartialEq,Eq)]
pub enum AutoStep {Scroll,StopEnd,StopGap,StopLimit}
pub struct AutoPacer {last_height:usize, unchanged:u8}
impl AutoPacer {
    pub fn new(height:usize)->Self{Self{last_height:height,unchanged:0}}
    /// Called before each controlled wheel step, after the previous frame settled.
    pub fn step(&mut self,height:usize,gap:bool,limit:bool)->AutoStep{
        if limit{return AutoStep::StopLimit}
        if gap{return AutoStep::StopGap}
        if height>self.last_height{self.unchanged=0;}else{self.unchanged=self.unchanged.saturating_add(1);}
        self.last_height=height;
        if self.unchanged>=3 {AutoStep::StopEnd}else{AutoStep::Scroll}
    }
}

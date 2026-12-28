use std::{cell::RefCell, ffi::{OsStr, OsString}, mem::{size_of, zeroed}, os::windows::ffi::{OsStrExt, OsStringExt}, path::PathBuf, process::Command, ptr::{null, null_mut}, thread, time::{Duration,Instant}};
use snipaste_longshot::{Rect, selection, dib, bar_position, AutoPacer, AutoStep};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{DataExchange::*, Memory::*, LibraryLoader::*, Threading::*, Diagnostics::ToolHelp::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*, Controls::*},
};
const COPY:usize=101;
const PIN:usize=102;
const CANCEL:usize=103;
const AUTO:usize=104;
const MODE:usize=105;
const TIMER:usize=5;
const CF_DIB_FORMAT:u32=8;
const TITLE:&str="Snipaste 长截图";
fn wide(s:&str)->Vec<u16>{OsStr::new(s).encode_wide().chain(Some(0)).collect()}
fn show_error(s:&str){unsafe{MessageBoxW(null_mut(),wide(s).as_ptr(),wide(TITLE).as_ptr(),MB_OK|MB_ICONERROR);}}
fn warning(hwnd:HWND,s:&str)->bool{unsafe{MessageBoxW(hwnd,wide(s).as_ptr(),wide(TITLE).as_ptr(),MB_YESNO|MB_ICONWARNING|MB_DEFBUTTON2)==IDYES}}
fn info(w:u32,h:u32)->BITMAPINFO {
    unsafe {let mut v:BITMAPINFO=zeroed(); v.bmiHeader.biSize=size_of::<BITMAPINFOHEADER>() as u32;
    v.bmiHeader.biWidth=w as i32;v.bmiHeader.biHeight=-(h as i32);v.bmiHeader.biPlanes=1;v.bmiHeader.biBitCount=32;v.bmiHeader.biCompression=BI_RGB;v}
}
pub(crate) struct ScreenGrabber {region:Rect,screen:HDC,dc:HDC,bmp:HBITMAP,old:HGDIOBJ,bits:*mut u8,bytes:usize}
impl ScreenGrabber {
    pub(crate) fn new(r:Rect)->Result<Self,String>{
        let n=u64::from(r.w)*u64::from(r.h);
        if n==0||n>50_000_000{return Err("桌面截图尺寸过大".into())}
        unsafe{
            let screen=GetDC(null_mut());if screen.is_null(){return Err("无法读取屏幕".into())}
            let dc=CreateCompatibleDC(screen);if dc.is_null(){ReleaseDC(null_mut(),screen);return Err("无法创建截图缓冲区".into())}
            let mut bits=null_mut();
            let bmp=CreateDIBSection(screen,&info(r.w,r.h),DIB_RGB_COLORS,&mut bits,null_mut(),0);
            if bmp.is_null()||bits.is_null(){if !bmp.is_null(){DeleteObject(bmp);}DeleteDC(dc);ReleaseDC(null_mut(),screen);return Err("截图缓冲区创建失败".into())}
            let old=SelectObject(dc,bmp);if old.is_null(){DeleteObject(bmp);DeleteDC(dc);ReleaseDC(null_mut(),screen);return Err("无法选择截图缓冲区".into())}
            Ok(Self{region:r,screen,dc,bmp,old,bits:bits.cast(),bytes:n as usize*4})
        }
    }
    pub(crate) fn grab(&mut self)->Result<Vec<u8>,String>{unsafe{
        let r=self.region;
        if BitBlt(self.dc,0,0,r.w as i32,r.h as i32,self.screen,r.x,r.y,SRCCOPY|CAPTUREBLT)==0{return Err("屏幕捕获失败".into())}
        GdiFlush();
        let mut data=std::slice::from_raw_parts(self.bits,self.bytes).to_vec();
        for p in data.chunks_exact_mut(4){p[3]=255}Ok(data)
    }}
}
impl Drop for ScreenGrabber{fn drop(&mut self){unsafe{SelectObject(self.dc,self.old);DeleteObject(self.bmp);DeleteDC(self.dc);ReleaseDC(null_mut(),self.screen);}}}
fn screenshot(r:Rect)->Result<Vec<u8>,String>{ScreenGrabber::new(r)?.grab()}
fn cursor()->(i32,i32){unsafe {let mut p:POINT=zeroed();GetCursorPos(&mut p);(p.x,p.y)}}
fn screen_bounds()->Rect{unsafe{Rect{x:GetSystemMetrics(SM_XVIRTUALSCREEN),y:GetSystemMetrics(SM_YVIRTUALSCREEN),w:GetSystemMetrics(SM_CXVIRTUALSCREEN).max(0) as u32,h:GetSystemMetrics(SM_CYVIRTUALSCREEN).max(0) as u32}}}
fn clipboard(hwnd:HWND,bytes:&[u8])->Result<(),String>{unsafe{
    // Allocate and populate first: do not empty existing clipboard unless capture is ready.
    let handle=GlobalAlloc(GMEM_MOVEABLE,bytes.len());
    if handle.is_null(){return Err("剪贴板缓冲区分配失败".into())}
    let dest=GlobalLock(handle);
    if dest.is_null(){GlobalFree(handle);return Err("剪贴板缓冲区锁定失败".into())}
    std::ptr::copy_nonoverlapping(bytes.as_ptr(),dest.cast(),bytes.len());GlobalUnlock(handle);
    let mut opened=false;
    for _ in 0..8 {if OpenClipboard(hwnd)!=0{opened=true;break}thread::sleep(Duration::from_millis(25));}
    if !opened{GlobalFree(handle);return Err("剪贴板正在被其他程序占用，请重试".into())}
    if EmptyClipboard()==0{CloseClipboard();GlobalFree(handle);return Err("无法更新剪贴板".into())}
    let ok=SetClipboardData(CF_DIB_FORMAT,handle);
    CloseClipboard();
    if ok.is_null(){GlobalFree(handle);return Err("写入剪贴板失败".into())}
    Ok(())
}}
fn find_snipaste()->Option<PathBuf>{unsafe{
    let snap=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0);
    if snap==INVALID_HANDLE_VALUE{return None}
    let mut e:PROCESSENTRY32W=zeroed();e.dwSize=size_of::<PROCESSENTRY32W>() as u32;
    let mut found=None;
    if Process32FirstW(snap,&mut e)!=0 {loop {
        let n=e.szExeFile.iter().position(|&c|c==0).unwrap_or(e.szExeFile.len());
        if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case("Snipaste.exe"){
            let p=OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,0,e.th32ProcessID);
            if !p.is_null(){let mut buf=vec![0u16;32768];let mut len=buf.len() as u32;
                if QueryFullProcessImageNameW(p,0,buf.as_mut_ptr(),&mut len)!=0 && len>0{
                    found=Some(PathBuf::from(OsString::from_wide(&buf[..len as usize])));
                }CloseHandle(p);
            }
            if found.is_some(){break}
        }
        if Process32NextW(snap,&mut e)==0{break}
    }}
    CloseHandle(snap);found
}}
fn snipaste_alias()->Option<PathBuf>{
    let p=PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Microsoft").join("WindowsApps").join("Snipaste.exe");
    std::fs::symlink_metadata(&p).ok().map(|_|p)
}
fn configured_path()->Result<Option<PathBuf>,String>{
    let mut args=std::env::args_os().skip(1);
    match args.next(){None=>Ok(snipaste_alias().or_else(find_snipaste)),Some(a) if a==OsStr::new("--snipaste")=>{
        let p=PathBuf::from(args.next().ok_or("缺少 Snipaste 路径")?);
        if args.next().is_some()||!p.is_absolute()||std::fs::symlink_metadata(&p).is_err(){return Err("请提供有效的 Snipaste.exe 绝对路径".into())}
        Ok(Some(p))
    },_=>Err("仅支持 --snipaste <绝对路径> 参数".into())}
}
// One retained off-screen surface for the entire selection interaction.
struct SelectionCanvas {dc:HDC,bmp:HBITMAP,old:HGDIOBJ}
impl SelectionCanvas {
    fn new(bounds:Rect)->Result<Self,String>{unsafe{
        let screen=GetDC(null_mut());if screen.is_null(){return Err("无法创建选区绘制缓冲区".into())}
        let dc=CreateCompatibleDC(screen);
        let bmp=if dc.is_null(){null_mut()}else{CreateCompatibleBitmap(screen,bounds.w as i32,bounds.h as i32)};
        ReleaseDC(null_mut(),screen);
        if dc.is_null()||bmp.is_null(){if !dc.is_null(){DeleteDC(dc);}return Err("无法创建选区绘制缓冲区".into())}
        let old=SelectObject(dc,bmp);
        if old.is_null(){DeleteObject(bmp);DeleteDC(dc);return Err("无法初始化选区绘制缓冲区".into())}
        Ok(Self{dc,bmp,old})
    }}
}
impl Drop for SelectionCanvas{fn drop(&mut self){unsafe{SelectObject(self.dc,self.old);DeleteObject(self.bmp);DeleteDC(self.dc);}}}
struct Select {
    bounds:Rect, original:Vec<u8>, dark:Vec<u8>, canvas:SelectionCanvas,
    start:Option<(i32,i32)>, end:Option<(i32,i32)>, chosen:Option<Rect>,
}
use crate::worker::{Worker,View};
struct Toolbar {
    region:Rect,worker:Worker,view:View,pinpath:Option<PathBuf>,
    font:HFONT,headline:HFONT,small:HFONT,w:i32,h:i32,scale:f32,preview_rect:RECT,
    scroll_top:Option<u32>,overview:bool,mode_button:HWND,target:HWND,auto:Option<AutoPacer>,next_step:Instant,notice:Option<String>,auto_button:HWND,
}
impl Toolbar {fn px(&self,v:i32)->i32{(v as f32*self.scale).round() as i32}}
thread_local!{
    static SELECT:RefCell<Option<Select>>=const{RefCell::new(None)};
    static TOOLBAR:RefCell<Option<Toolbar>>=const{RefCell::new(None)};
}
unsafe extern "system" fn select_proc(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT{
    match msg {
        WM_ERASEBKGND=>1,
        WM_PAINT=>{
            let mut ps:PAINTSTRUCT=zeroed();let window_dc=BeginPaint(hwnd,&mut ps);
            SELECT.with(|cell|{
                if let Ok(s)=cell.try_borrow(){if let Some(s)=s.as_ref(){
                    let r=s.bounds;let dc=s.canvas.dc;StretchDIBits(dc,0,0,r.w as i32,r.h as i32,0,0,r.w as i32,r.h as i32,s.dark.as_ptr().cast(),&info(r.w,r.h),DIB_RGB_COLORS,SRCCOPY);
                    let font=CreateFontW(-25,0,0,0,500,0,0,0,DEFAULT_CHARSET as u32,OUT_DEFAULT_PRECIS as u32,CLIP_DEFAULT_PRECIS as u32,ANTIALIASED_QUALITY as u32,DEFAULT_PITCH as u32,wide("Microsoft YaHei UI").as_ptr());
                    let oldf=SelectObject(dc,font);SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,0x00ffffff);
                    let caption=wide("拖动框选滚动内容  ·  避开固定导航和滚动条  ·  Esc 取消");
                    TextOutW(dc,24,24,caption.as_ptr(),caption.len() as i32-1);
                    if let (Some(a),Some(b))=(s.start,s.end){
                        let x=a.0.min(b.0)-r.x;let y=a.1.min(b.1)-r.y;
                        let x2=a.0.max(b.0)-r.x;let y2=a.1.max(b.1)-r.y;
                        let saved=SaveDC(dc);
                        if saved!=0 {
                            IntersectClipRect(dc,x,y,x2,y2);
                            StretchDIBits(dc,0,0,r.w as i32,r.h as i32,0,0,r.w as i32,r.h as i32,s.original.as_ptr().cast(),&info(r.w,r.h),DIB_RGB_COLORS,SRCCOPY);
                            RestoreDC(dc,saved);
                        }
                        let pen=CreatePen(PS_SOLID,3,0x00e6c22e);
                        let oldp=SelectObject(dc,pen);let oldb=SelectObject(dc,GetStockObject(NULL_BRUSH));
                        Rectangle(dc,x,y,a.0.max(b.0)-r.x,a.1.max(b.1)-r.y);
                        SetTextColor(dc,0x00ffffff);let size=wide(&format!("{} × {}",(a.0-b.0).abs(),(a.1-b.1).abs()));
                        TextOutW(dc,x+8,y+8,size.as_ptr(),size.len() as i32-1);
                        SelectObject(dc,oldb);SelectObject(dc,oldp);DeleteObject(pen);
                    }
                    SelectObject(dc,oldf);DeleteObject(font);
                    // Never present the dimmed background without its selection overlay.
                    BitBlt(window_dc,0,0,r.w as i32,r.h as i32,dc,0,0,SRCCOPY);
                }}
            });EndPaint(hwnd,&ps);0
        },
        WM_LBUTTONDOWN=>{let p=cursor();SELECT.with(|c|{if let Some(s)=c.borrow_mut().as_mut(){s.start=Some(p);s.end=Some(p)}});SetCapture(hwnd);InvalidateRect(hwnd,null(),0);0},
        WM_MOUSEMOVE=>{let dragging=SELECT.with(|c|{if let Some(s)=c.borrow_mut().as_mut(){if s.start.is_some(){let p=cursor();if s.end!=Some(p){s.end=Some(p);return true}}}false});if dragging{InvalidateRect(hwnd,null(),0);}0},
        WM_LBUTTONUP=>{
            ReleaseCapture();
            let selected=SELECT.with(|c|{let mut c=c.borrow_mut();let Some(s)=c.as_mut()else{return false};s.chosen=s.start.and_then(|a|selection(a,cursor(),s.bounds));s.start=None;s.end=None;s.chosen.is_some()});
            if selected{DestroyWindow(hwnd);}else{InvalidateRect(hwnd,null(),0);}0
        },
        WM_KEYDOWN if w==VK_ESCAPE as usize=>{DestroyWindow(hwnd);0},
        WM_RBUTTONDOWN|WM_CLOSE=>{DestroyWindow(hwnd);0},
        WM_DESTROY=>{PostQuitMessage(0);0},
        _=>DefWindowProcW(hwnd,msg,w,l),
    }
}
fn color(r:u8,g:u8,b:u8)->COLORREF{r as u32 | ((g as u32)<<8) | ((b as u32)<<16)}
unsafe fn fill(dc:HDC,r:RECT,c:COLORREF){
    let b=CreateSolidBrush(c);FillRect(dc,&r,b);DeleteObject(b);
}
unsafe fn rounded(dc:HDC,r:RECT,rad:i32,c:COLORREF){
    let b=CreateSolidBrush(c);let oldb=SelectObject(dc,b);let oldp=SelectObject(dc,GetStockObject(NULL_PEN));
    RoundRect(dc,r.left,r.top,r.right,r.bottom,rad,rad);
    SelectObject(dc,oldp);SelectObject(dc,oldb);DeleteObject(b);
}
unsafe fn label(dc:HDC,text:&str,mut r:RECT,font:HFONT,c:COLORREF,flags:u32){
    let old=SelectObject(dc,font);SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,c);
    let txt=wide(text);DrawTextW(dc,txt.as_ptr(),-1,&mut r,flags|DT_NOPREFIX|DT_SINGLELINE|DT_END_ELLIPSIS);SelectObject(dc,old);
}
fn rect(x:i32,y:i32,w:i32,h:i32)->RECT{RECT{left:x,top:y,right:x+w,bottom:y+h}}
fn max_top(t:&Toolbar)->u32{t.view.preview.h.saturating_sub((t.preview_rect.bottom-t.preview_rect.top-2*t.px(6)).max(1) as u32)}
fn top(t:&Toolbar)->u32{t.scroll_top.unwrap_or_else(||max_top(t)).min(max_top(t))}
unsafe fn paint_panel(hwnd:HWND){
    let mut ps:PAINTSTRUCT=zeroed();let dc=BeginPaint(hwnd,&mut ps);
    TOOLBAR.with(|c|{let Ok(c)=c.try_borrow()else{return};let Some(t)=c.as_ref()else{return};
        let mem=CreateCompatibleDC(dc);let bmp=CreateCompatibleBitmap(dc,t.w,t.h);
        let buffer=!mem.is_null()&&!bmp.is_null();
        let dst=if buffer{mem}else{dc};let old=if buffer{SelectObject(mem,bmp)}else{null_mut()};
        let p=|v|t.px(v);let bg=color(17,24,35);let soft=color(30,41,56);let accent=color(57,210,179);let fg=color(236,244,250);let secondary=color(151,169,188);
        fill(dst,rect(0,0,t.w,t.h),bg);
        label(dst,"长截图",rect(p(14),p(8),t.w-p(96),p(26)),t.headline,fg,DT_VCENTER);
        let pill=rect(t.w-p(74),p(12),p(60),p(20));rounded(dst,pill,p(10),if t.auto.is_some(){color(17,74,67)}else{soft});
        label(dst,if t.auto.is_some(){"自动滚动"}else{"手动"},pill,t.small,if t.auto.is_some(){accent}else{secondary},DT_CENTER|DT_VCENTER);
        let (state,sc)=if let Some(s)=&t.notice{(s.as_str(),secondary)}else if t.view.limit{("达到安全上限，当前长图已保留",color(255,194,102))}else if t.view.gap{(if t.view.gap_since.is_some_and(|g|g.elapsed()<Duration::from_millis(220)){"正在对齐下一帧…"}else{"画面未对齐，请稍微回滚"},color(255,194,102))}else{("已连接 · 可以开始滚动",accent)};
        label(dst,state,rect(p(14),p(37),t.w-p(28),p(19)),t.small,sc,DT_VCENTER);
        label(dst,&format!("{} × {} px",t.view.width,t.view.height),rect(p(14),p(58),t.w-p(26),p(19)),t.font,fg,DT_VCENTER);
        let vr=t.preview_rect;
        rounded(dst,vr,p(9),color(39,50,65));
        let pad=p(6);let inner=rect(vr.left+pad,vr.top+pad,vr.right-vr.left-2*pad,vr.bottom-vr.top-2*pad);
        let preview=&t.view.preview;
        if preview.h>0&&preview.w>0&&t.overview {
            let aw=(inner.right-inner.left).max(1);
            let ah=(inner.bottom-inner.top).max(1);
            let factor=(aw as f64/preview.w as f64).min(ah as f64/preview.h as f64).min(1.0);
            let iw=(preview.w as f64*factor).round().max(1.0) as i32;
            let ih=(preview.h as f64*factor).round().max(1.0) as i32;
            let x=inner.left+(aw-iw)/2;let y=inner.top+(ah-ih)/2;
            SetStretchBltMode(dst,HALFTONE);
            StretchDIBits(dst,x,y,iw,ih,0,0,preview.w as i32,preview.h as i32,preview.pixels.as_ptr().cast(),&info(preview.w,preview.h),DIB_RGB_COLORS,SRCCOPY);
        }else if preview.h>0&&preview.w>0{
            let iy=top(t).min(preview.h-1);
            let rows=(inner.bottom-inner.top).max(1) as u32;
            let ih=rows.min(preview.h-iy);
            let iw=(preview.w as i32).min(inner.right-inner.left-p(4)).max(1);
            let x=inner.left+(inner.right-inner.left-iw)/2;
            let stride=preview.w as usize*4;
            let start=iy as usize*stride;
            if start+ih as usize*stride<=preview.pixels.len(){
                SetStretchBltMode(dst,HALFTONE);
                StretchDIBits(dst,x,inner.top,iw,ih as i32,0,0,preview.w as i32,ih as i32,
                    preview.pixels[start..].as_ptr().cast(),&info(preview.w,ih),DIB_RGB_COLORS,SRCCOPY);
            }
            if preview.h>rows{
                let track=inner.bottom-inner.top;let th=((track as i64*rows as i64/preview.h as i64) as i32).max(p(12));
                let dy=(track-th) as u64*iy as u64/(preview.h-rows).max(1) as u64;
                rounded(dst,rect(vr.right-p(5),inner.top+dy as i32,p(3),th),p(3),color(121,145,160));
            }
        }
        let hint=if t.overview{"实时全图"}else if t.scroll_top.is_some(){"滚轮向下恢复跟随"}else{"实时预览 · 跟随末尾"};
        label(dst,hint,rect(p(14),vr.bottom+p(3),t.w-p(90),p(18)),t.small,secondary,DT_VCENTER);
        if buffer{BitBlt(dc,0,0,t.w,t.h,mem,0,0,SRCCOPY);SelectObject(mem,old);}
        if !bmp.is_null(){DeleteObject(bmp);}if !mem.is_null(){DeleteDC(mem);}
    });EndPaint(hwnd,&ps);
}
unsafe fn draw_button(l:LPARAM){
    if l==0{return}let d=&*(l as *const DRAWITEMSTRUCT);
    TOOLBAR.with(|c|{let Ok(c)=c.try_borrow()else{return};let Some(t)=c.as_ref()else{return};
        let id=d.CtlID as usize;let r=d.rcItem;
        let (text,bg,fg)=match id {
            PIN=>("贴图到桌面",color(26,167,144),color(3,30,27)),
            COPY=>("复制图片",color(45,61,78),color(238,246,250)),
            AUTO=>(if t.auto.is_some(){"暂停自动滚动"}else{"自动滚动"},color(35,58,70),color(89,226,197)),
            CANCEL=>("取消  Esc",color(30,41,56),color(185,202,217)),
            MODE=>(if t.overview{"看细节"}else{"看全图"},color(30,41,56),color(89,226,197)),_=>return};
        let pressed=d.itemState&ODS_SELECTED!=0;
        let bg=if pressed {bg ^ 0x00171717}else{bg};
        fill(d.hDC,r,color(17,24,35));
        rounded(d.hDC,r,t.px(8),bg);
        label(d.hDC,text,r,if id==MODE{t.small}else{t.font},fg,DT_CENTER|DT_VCENTER);
    });
}
fn contains(r:Rect,x:i32,y:i32)->bool{x>=r.x&&y>=r.y&&(x as i64)<r.right()&&(y as i64)<r.bottom()}
fn root_at(x:i32,y:i32)->HWND{unsafe{let h=WindowFromPoint(POINT{x,y});if h.is_null(){h}else{GetAncestor(h,GA_ROOT)}}}
fn wheel_down()->bool{
    unsafe{
        let mut i:INPUT=zeroed();i.r#type=INPUT_MOUSE;
        i.Anonymous.mi=MOUSEINPUT{dx:0,dy:0,mouseData:(-120i32) as u32,dwFlags:MOUSEEVENTF_WHEEL,time:0,dwExtraInfo:0};
        SendInput(1,&i,size_of::<INPUT>() as i32)==1
    }
}
fn stop_auto(t:&mut Toolbar,message:&str){t.auto=None;t.notice=Some(message.to_owned());unsafe{InvalidateRect(t.auto_button,null(),0);}}
fn toggle_auto(hwnd:HWND){
    TOOLBAR.with(|c|{
        let mut c=c.borrow_mut();let Some(t)=c.as_mut()else{return};
        if t.auto.is_some(){stop_auto(t,"已暂停 · 可以手动滚动");}
        else if t.view.gap||t.view.limit{t.notice=Some("请先恢复可匹配的画面".into());}
        else {
            let r=t.region;let x=r.x+r.w as i32/2;let y=r.y+r.h as i32/2;
            if t.target.is_null()||root_at(x,y)!=t.target{t.notice=Some("原滚动窗口已改变，不能自动滚动".into());}
            else {
                unsafe{SetForegroundWindow(t.target);SetCursorPos(x,y);}
                t.auto=Some(AutoPacer::new(t.view.height));t.next_step=Instant::now()+Duration::from_millis(180);
                t.notice=None;unsafe{InvalidateRect(t.auto_button,null(),0);}
            }
        }
    });unsafe{InvalidateRect(hwnd,null(),0);}
}
fn tick(hwnd:HWND){
    unsafe{if GetAsyncKeyState(VK_ESCAPE as i32)<0{DestroyWindow(hwnd);return}}
    let changed=TOOLBAR.with(|c|{
        let Ok(mut c)=c.try_borrow_mut()else{return false};let Some(t)=c.as_mut()else{return false};
        let view=t.worker.view();let mut redraw=view.revision!=t.view.revision;
        if view.gap && view.gap_since.is_some_and(|g|g.elapsed() < Duration::from_millis(350)){redraw=true;}
        if redraw{if view.height>t.view.height||view.gap {t.notice=None;} t.view=view;}
        if t.auto.is_some(){
            let p=cursor();
            let message=if t.view.limit{Some("已达上限 · 自动滚动停止")}
                else if t.view.gap && t.view.gap_since.is_some_and(|g|g.elapsed()>=Duration::from_millis(260)){Some("检测到不重叠 · 自动滚动已暂停")}
                else if !contains(t.region,p.0,p.1){Some("鼠标离开选区 · 已暂停")}
                else if root_at(p.0,p.1)!=t.target||unsafe{GetForegroundWindow()!=t.target}{Some("窗口焦点改变 · 已暂停")}
                else{None};
            if t.view.gap {redraw=true;}
            if let Some(m)=message{stop_auto(t,m);redraw=true;}
            else if !t.view.gap&&Instant::now()>=t.next_step&&t.view.last_change.elapsed()>=Duration::from_millis(85){
                let step=t.auto.as_mut().unwrap().step(t.view.height,t.view.gap,t.view.limit);
                match step {
                    AutoStep::Scroll=>{if !wheel_down(){stop_auto(t,"无法发送滚轮 · 改用手动滚动");redraw=true;}t.next_step=Instant::now()+Duration::from_millis(340);},
                    AutoStep::StopEnd=>{stop_auto(t,"内容未继续增长 · 已暂停");redraw=true;},
                    AutoStep::StopGap=>{stop_auto(t,"画面未对齐 · 请稍微回滚");redraw=true;},
                    AutoStep::StopLimit=>{stop_auto(t,"已达上限 · 自动滚动停止");redraw=true;},
                }
            }
        }
        redraw
    });
    if changed{unsafe{InvalidateRect(hwnd,null(),0);}}
}
fn finish(hwnd:HWND,pin:bool){
    unsafe{KillTimer(hwnd,TIMER);}
    let uncertain=TOOLBAR.with(|c|{let mut c=c.borrow_mut();let Some(t)=c.as_mut()else{return true};
         stop_auto(t,"正在导出");t.worker.freeze();t.view=t.worker.view();t.view.gap});
    if uncertain && !warning(hwnd,"最后一段未能对齐。是否只导出已经可靠拼接的部分？"){
        TOOLBAR.with(|c|{if let Some(t)=c.borrow_mut().as_mut(){t.worker.resume();t.notice=None;}});
        unsafe{SetTimer(hwnd,TIMER,60,None);}return
    }
    let result=TOOLBAR.with(|c|{
        let c=c.borrow();let Some(t)=c.as_ref()else{return Err("截图未初始化".to_string())};
        let (w,h,pixels)=t.worker.image()?;let bytes=dib(w,h,&pixels)?;
        clipboard(hwnd,&bytes)?;
        if pin {
            let path=t.pinpath.clone().or_else(snipaste_alias);
            if let Some(path)=path {
                let result=Command::new(&path).args(["paste","--clipboard"]).spawn();
                if let Err(e)=result{
                    if let Some(fallback)=snipaste_alias().filter(|p|p!=&path){
                        if Command::new(fallback).args(["paste","--clipboard"]).spawn().is_ok(){return Ok(None)}
                    }
                    return Ok(Some(format!("已复制图片，但 Snipaste 调用失败：{e}。可按 F3 贴图。")))
                }
            }else{return Ok(Some("图片已复制；未找到 Snipaste，按 F3 贴图。".into()))}
        }Ok(None)
    });
    match result{
        Ok(m)=>{unsafe{DestroyWindow(hwnd);}if let Some(m)=m{show_error(&m)}},
        Err(e)=>{show_error(&e);TOOLBAR.with(|c|{if let Some(t)=c.borrow_mut().as_mut(){t.notice=None;t.worker.resume();}});unsafe{SetTimer(hwnd,TIMER,60,None);}}
    }
}
unsafe extern "system" fn bar_proc(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT{
    match msg{
        WM_ERASEBKGND=>1,
        WM_PAINT=>{paint_panel(hwnd);0},
        WM_DRAWITEM=>{draw_button(l);1},
        WM_TIMER=>{tick(hwnd);0},
        WM_MOUSEWHEEL=>{let delta=((w>>16) as i16) as i32;TOOLBAR.with(|c|{if let Some(t)=c.borrow_mut().as_mut(){let pos=top(t) as i64-(delta as i64*t.px(92) as i64/120);let max=max_top(t);let next=pos.clamp(0,max as i64) as u32;t.overview=false;InvalidateRect(t.mode_button,null(),0);t.scroll_top=if next==max{None}else{Some(next)};}});
           InvalidateRect(hwnd,null(),0);0},
        WM_COMMAND=>{match w&0xffff{COPY=>finish(hwnd,false),PIN=>finish(hwnd,true),AUTO=>toggle_auto(hwnd),MODE=>{TOOLBAR.with(|c|{if let Some(t)=c.borrow_mut().as_mut(){t.overview=!t.overview;t.scroll_top=None;InvalidateRect(t.mode_button,null(),0);}});InvalidateRect(hwnd,null(),0);},CANCEL=>{DestroyWindow(hwnd);},_=>{}};0},
        WM_CLOSE=>{DestroyWindow(hwnd);0},
        WM_DESTROY=>{KillTimer(hwnd,TIMER);PostQuitMessage(0);0},
        _=>DefWindowProcW(hwnd,msg,w,l),
    }
}
unsafe fn register(name:&str,proc:WNDPROC,h: HINSTANCE)->bool{
    let class=wide(name);let wc=WNDCLASSW {style:CS_HREDRAW|CS_VREDRAW,lpfnWndProc:proc,cbClsExtra:0,cbWndExtra:0,hInstance:h,hIcon:null_mut(),hCursor:LoadCursorW(null_mut(),if name=="LongshotSelect" {IDC_CROSS}else{IDC_ARROW}),hbrBackground:(COLOR_WINDOW+1) as HBRUSH,lpszMenuName:null(),lpszClassName:class.as_ptr()};
    RegisterClassW(&wc)!=0
}
unsafe fn loop_messages(){let mut m:MSG=zeroed();loop{let r=GetMessageW(&mut m,null_mut(),0,0);if r<=0{break}TranslateMessage(&m);DispatchMessageW(&m);}}
fn place_bar(r:Rect,w:u32,h:u32)->Option<(i32,i32)>{
    unsafe{
        let sr=RECT{left:r.x,top:r.y,right:r.right() as i32,bottom:r.bottom() as i32};
        let mon=MonitorFromRect(&sr,MONITOR_DEFAULTTONEAREST);
        let mut mi:MONITORINFO=zeroed();mi.cbSize=size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon,&mut mi)==0{return None}
        let b=mi.rcWork;
        bar_position(r,Rect{x:b.left,y:b.top,w:(b.right-b.left).max(0) as u32,h:(b.bottom-b.top).max(0) as u32},w,h)
    }
}
unsafe fn child(parent:HWND,h:HINSTANCE,class:&str,text:&str,id:usize,x:i32,y:i32,w:i32,height:i32,style:u32,font:HFONT)->HWND{
    let ctrl=CreateWindowExW(0,wide(class).as_ptr(),wide(text).as_ptr(),WS_CHILD|WS_VISIBLE|style,x,y,w,height,parent,id as HMENU,h,null_mut());
    if !ctrl.is_null(){SendMessageW(ctrl,WM_SETFONT,font as WPARAM,1);}
    ctrl
}
struct MutexGuard(HANDLE);
impl Drop for MutexGuard {fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
pub fn run(){
    // Only exists during one capture, not a service or resident hotkey listener.
    let _guard=unsafe{
        let h=CreateMutexW(null(),0,wide("Local\\Zank.SnipasteLongShot.Capture").as_ptr());
        if h.is_null(){show_error("无法启动截图会话");return}
        if GetLastError()==ERROR_ALREADY_EXISTS{CloseHandle(h);return}
        MutexGuard(h)
    };
    if std::env::var_os("RAYON_NUM_THREADS").is_none(){std::env::set_var("RAYON_NUM_THREADS","4");}
    let pinpath=match configured_path(){Ok(p)=>p,Err(e)=>{show_error(&e);return}};
    unsafe{
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let prev=GetForegroundWindow();
        let bounds=screen_bounds();let original=match screenshot(bounds){Ok(v)=>v,Err(e)=>{show_error(&e);return}};
        let mut dark=original.clone();
        for p in dark.chunks_exact_mut(4){for c in &mut p[..3]{*c=(*c as u16*58/100) as u8}}
        let inst=GetModuleHandleW(null());
        if !register("LongshotSelect",Some(select_proc),inst)||!register("LongshotBar",Some(bar_proc),inst){show_error("创建窗口类失败");return}
        let canvas=match SelectionCanvas::new(bounds){Ok(v)=>v,Err(e)=>{show_error(&e);return}};
        SELECT.with(|c|*c.borrow_mut()=Some(Select{bounds,original,dark,canvas,start:None,end:None,chosen:None}));
        let hwnd=CreateWindowExW(WS_EX_TOPMOST|WS_EX_TOOLWINDOW,wide("LongshotSelect").as_ptr(),wide(TITLE).as_ptr(),WS_POPUP,bounds.x,bounds.y,bounds.w as i32,bounds.h as i32,null_mut(),null_mut(),inst,null_mut());
        if hwnd.is_null(){show_error("无法创建选择窗口");return}
        ShowWindow(hwnd,SW_SHOW);SetForegroundWindow(hwnd);SetFocus(hwnd);loop_messages();
        let region=SELECT.with(|c|c.borrow_mut().take().and_then(|s|s.chosen));let Some(region)=region else{return};
        if !prev.is_null(){SetForegroundWindow(prev);}
        // Screen must settle after overlay destruction before taking the first real frame.
        thread::sleep(Duration::from_millis(230));
        let dpi=GetDpiForSystem().max(96) as f32/96.0;
        // Prefer a tall side preview, then a compact preview wherever real monitor space allows.
        let sizes=[(284,500),(260,440),(240,340),(420,250),(300,260),(240,240)];
        let chosen=[dpi,dpi.min(1.0)].into_iter().find_map(|scale|sizes.into_iter().find_map(|(w,h)|{
            let (bw,bh)=((w as f32*scale).round() as i32,(h as f32*scale).round() as i32);
            place_bar(region,bw as u32,bh as u32).map(|(x,y)|(x,y,bw,bh,scale))
        }));
        let Some((bx,by,bw,bh,scale))=chosen else{show_error("选区太大，无法在选区外显示预览。请重新框选并留出屏幕空间。");return};
        let p=|v:i32|(v as f32*scale).round() as i32;
        let first=match screenshot(region){Ok(v)=>v,Err(e)=>{show_error(&e);return}};
        let preview_rect=rect(p(12),p(82),bw-p(24),bh-p(188));
        let worker=match Worker::start(region,first,(preview_rect.right-preview_rect.left-p(16)).max(40) as u32){Ok(w)=>w,Err(e)=>{show_error(&e);return}};
        let target=root_at(region.x+region.w as i32/2,region.y+region.h as i32/2);
        let toolbar=CreateWindowExW(WS_EX_TOPMOST|WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE,wide("LongshotBar").as_ptr(),wide(TITLE).as_ptr(),WS_POPUP|WS_CLIPCHILDREN,bx,by,bw,bh,null_mut(),null_mut(),inst,null_mut());
        if toolbar.is_null(){show_error("无法创建预览面板");return}
        let rounded_region=CreateRoundRectRgn(0,0,bw+1,bh+1,p(14),p(14));
        if !rounded_region.is_null(){if SetWindowRgn(toolbar,rounded_region,1)==0{DeleteObject(rounded_region);}}
        let mkfont=|size:i32,weight:i32|CreateFontW(-p(size),0,0,0,weight,0,0,0,DEFAULT_CHARSET as u32,OUT_DEFAULT_PRECIS as u32,CLIP_DEFAULT_PRECIS as u32,CLEARTYPE_QUALITY as u32,DEFAULT_PITCH as u32,wide("Microsoft YaHei UI").as_ptr());
        let font=mkfont(14,500);let headline=mkfont(20,600);let small=mkfont(12,400);
        let gutter=p(8);let margin=p(12);let body=bw-2*margin;let half=(body-gutter)/2;
        let y1=bh-p(78);let y2=bh-p(39);
        let auto_btn=child(toolbar,inst,"BUTTON","自动滚动",AUTO,margin,y1,half,p(34),BS_OWNERDRAW as u32,font);
        let _=child(toolbar,inst,"BUTTON","取消",CANCEL,margin+half+gutter,y1,body-half-gutter,p(34),BS_OWNERDRAW as u32,font);
        let _=child(toolbar,inst,"BUTTON","复制图片",COPY,margin,y2,half,p(32),BS_OWNERDRAW as u32,font);
        let _=child(toolbar,inst,"BUTTON","贴图",PIN,margin+half+gutter,y2,body-half-gutter,p(32),BS_OWNERDRAW as u32,font);
        let mode_btn=child(toolbar,inst,"BUTTON","看全图",MODE,bw-p(74),preview_rect.bottom+p(2),p(62),p(21),BS_OWNERDRAW as u32,small);
        let view=worker.view();
        TOOLBAR.with(|c|*c.borrow_mut()=Some(Toolbar{region,worker,view,pinpath,font,headline,small,w:bw,h:bh,scale,preview_rect,scroll_top:None,overview:false,mode_button:mode_btn,target,auto:None,next_step:Instant::now(),notice:None,auto_button:auto_btn}));
        ShowWindow(toolbar,SW_SHOWNOACTIVATE);
        if SetTimer(toolbar,TIMER,60,None)==0{DestroyWindow(toolbar);show_error("无法启动预览刷新");}else{loop_messages();}
        TOOLBAR.with(|c|{if let Some(t)=c.borrow_mut().take(){DeleteObject(t.font);DeleteObject(t.headline);DeleteObject(t.small);}});

    }
}

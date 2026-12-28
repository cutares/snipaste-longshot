use snipaste_longshot::*;
fn frame(start:usize,w:usize,h:usize)->Vec<u8>{
 let mut out=Vec::with_capacity(w*h*4);
 for y in start..start+h {for x in 0..w {
   let mut z=(y as u64 * 1000003 + x as u64).wrapping_mul(0x9e3779b97f4a7c15); z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9); z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb); let n=(z^(z>>31)) as u8;
   out.extend_from_slice(&[n,n.wrapping_mul(7),n.wrapping_add(31),255]);
 }} out
}
#[test] fn inverted_drag_and_negative_monitor() {
 let b=Rect{x:-1920,y:0,w:3840,h:1080};
 assert_eq!(selection((-120,260),(-400,20),b),Some(Rect{x:-400,y:20,w:280,h:240}));
 assert!(selection((1,1),(2,2),b).is_none());
 assert!(selection((-1930,0),(-1700,200),b).is_none());
}
#[test]fn dib_is_bottom_up_32bit(){let data=[1,2,3,255,5,6,7,255];let bytes=dib(1,2,&data).unwrap();
 assert_eq!(bytes.len(),48); assert_eq!(&bytes[0..4],&40u32.to_le_bytes());assert_eq!(&bytes[8..12],&2i32.to_le_bytes());
 assert_eq!(&bytes[40..],&[5,6,7,255,1,2,3,255]);assert!(dib(1,2,&[0]).is_err());
}
#[test]fn joins_frames_and_deduplicates(){
 let mut c=Capture::new(128,160).unwrap();
 let a=frame(0,128,160); let b=frame(72,128,160);
 assert_eq!(c.push(&a).unwrap(),Update::New); assert_eq!(c.height(),160);
 assert_eq!(c.push(&a).unwrap(),Update::Same); assert_eq!(c.height(),160);
 assert_eq!(c.push(&b).unwrap(),Update::New); assert_eq!(c.height(),232);
 assert_eq!(c.pixels(),frame(0,128,232));
 assert_eq!(c.push(&a).unwrap(),Update::Same);assert_eq!(c.height(),232);
}
#[test]fn rejects_jump_without_destroying_result(){
 let mut c=Capture::new(128,160).unwrap();let a=frame(0,128,160);
 c.push(&a).unwrap(); assert_eq!(c.push(&frame(9001,128,160)).unwrap(),Update::NoOverlap);
 assert_eq!(c.pixels(),a);
 assert_eq!(c.push(&frame(64,128,160)).unwrap(),Update::New);
 assert_eq!(c.height(),224);
}
#[test]fn rejects_huge_dimensions_and_bad_frame(){
 assert!(Capture::new(100000,100000).is_err());
 let mut c=Capture::new(128,160).unwrap();assert!(c.push(&[1]).is_err());
}
#[test] fn control_bar_never_overlays_capture(){
 let b=Rect{x:-1920,y:0,w:1920,h:1080};
 let r=Rect{x:-1720,y:150,w:1400,h:800};
 let p=bar_position(r,b,420,105).expect("room above");
 assert!(p.0>=b.x&&p.1>=b.y);
 assert!(i64::from(p.0)+420<=b.right()&&i64::from(p.1)+105<=b.bottom());
 assert!(i64::from(p.0)+420<=i64::from(r.x)||i64::from(p.0)>=r.right()||i64::from(p.1)+105<=i64::from(r.y)||i64::from(p.1)>=r.bottom());
 assert!(bar_position(b,b,420,105).is_none());
}
#[test] fn preview_tracks_entire_stitched_pixels_without_stretching() {
 let mut c=Capture::new(128,160).unwrap();c.push(&frame(0,128,160)).unwrap();c.push(&frame(72,128,160)).unwrap();
 let t=c.preview(64);
 assert_eq!((t.w,t.h,t.pixels.len()),(64,116,64*116*4));
 let full=c.pixels();
 assert_eq!(&t.pixels[..4],&full[..4]);
 assert_eq!(&t.pixels[(115*64+63)*4..], &full[(230*128+126)*4..(230*128+127)*4]);
}
#[test] fn auto_pacer_stops_on_gap_or_end_and_continues_on_growth(){
 let mut a=AutoPacer::new(160);
 assert_eq!(a.step(232,false,false),AutoStep::Scroll);
 assert_eq!(a.step(232,false,false),AutoStep::Scroll);
 assert_eq!(a.step(232,false,false),AutoStep::Scroll);
 assert_eq!(a.step(232,false,false),AutoStep::StopEnd);
 assert_eq!(AutoPacer::new(160).step(200,true,false),AutoStep::StopGap);
 assert_eq!(AutoPacer::new(160).step(200,false,true),AutoStep::StopLimit);
}

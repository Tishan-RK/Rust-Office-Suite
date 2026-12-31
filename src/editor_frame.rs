//! The window on the desktop. Documents and the start screen are child windows
//! inside it, so changing a tab never hides or shows a real window: the next
//! page is painted on top of the old one and there is nothing to flash.
//! A frame holds one row of tabs, or two next to each other with a divider.
use super::*;
use std::cell::{Cell,RefCell};
struct Frame{hwnd:HWND,/// Part of the width that the left side gets.
    share:f32,together:bool,grab:bool,focus:HWND,/// Where the window was before it covered the whole screen.
    full:Option<WINDOWPLACEMENT>}
thread_local!{static FRAMES:RefCell<Vec<Frame>>=const{RefCell::new(vec![])};static HOME:Cell<HWND>=const{Cell::new(null_mut())};static FOLLOWS:Cell<bool>=const{Cell::new(false)};}
const CLASS:&str="RustOfficeSuiteWindow";const DIVIDER:i32=6;
/// Narrowest side of a split window.
const SIDE:i32=480;
fn with<T>(h:HWND,f:impl FnOnce(&mut Frame)->T)->Option<T>{FRAMES.try_with(|v|v.borrow_mut().iter_mut().find(|v|v.hwnd==h).map(f)).ok().flatten()}
pub(super) unsafe fn root(h:HWND)->HWND{unsafe{GetAncestor(h,GA_ROOT)}}
/// Whether a child is switched on, no matter what covers it.
pub(super) unsafe fn on(h:HWND)->bool{unsafe{!h.is_null()&&GetWindowLongPtrW(h,GWL_STYLE) as u32&WS_VISIBLE!=0}}
unsafe fn style(h:HWND,dark:bool){unsafe{style_window(h,dark);}}
/// Light or dark for every open window and everything in it.
pub(in crate::ui) unsafe fn recolour(dark:bool){unsafe{
    for h in tabs::all(){let p=tabs::state(h);if !p.is_null(){(*p).dark=dark;}}
    for f in FRAMES.with(|v|v.borrow().iter().map(|f|f.hwnd).collect::<Vec<_>>()){style(f,dark);RedrawWindow(f,null(),null_mut(),RDW_INVALIDATE|RDW_ERASE|RDW_FRAME|RDW_ALLCHILDREN);}
}}
pub(in crate::ui) unsafe fn new(place:Option<RECT>,dark:bool)->HWND{unsafe{
    let class=wide(CLASS);let i=GetModuleHandleW(null());let wc=WNDCLASSW{lpfnWndProc:Some(proc),hInstance:i,hIcon:LoadIconW(i,1 as _),hCursor:LoadCursorW(null_mut(),IDC_ARROW),lpszClassName:class.as_ptr(),..std::mem::zeroed()};RegisterClassW(&wc);
    let dpi=GetDpiForSystem().max(96) as i32;let (mut x,mut y,mut w,mut h)=(CW_USEDEFAULT,CW_USEDEFAULT,1200*dpi/96,820*dpi/96);if cfg!(test){(x,y)=(-6000,40);}if let Some(r)=place{(x,y,w,h)=(r.left,r.top,r.right-r.left,r.bottom-r.top);}
    let f=CreateWindowExW(0,class.as_ptr(),wide("Rust Office").as_ptr(),WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,x,y,w,h,null_mut(),null_mut(),i,null());if f.is_null(){return f;}
    FRAMES.with(|v|v.borrow_mut().push(Frame{hwnd:f,share:0.5,together:false,grab:false,focus:null_mut(),full:None}));style(f,dark);SetWindowPos(f,null_mut(),0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE|SWP_FRAMECHANGED);f
}}
pub(in crate::ui) fn set_home(h:HWND){HOME.with(|v|v.set(h));}
pub(in crate::ui) fn home()->Option<HWND>{Some(HOME.with(|v|v.get())).filter(|h|!h.is_null()&&unsafe{IsWindow(*h)}!=0)}
/// The start screen, if this frame shows it.
pub(super) unsafe fn home_in(f:HWND)->Option<HWND>{unsafe{home().filter(|h|GetParent(*h)==f&&on(*h))}}
pub(super) unsafe fn docs(f:HWND)->Vec<HWND>{unsafe{tabs::all().into_iter().filter(|h|GetParent(*h)==f).collect()}}
/// The rows of tabs in a frame, from left to right.
pub(super) unsafe fn sides(f:HWND)->Vec<Vec<HWND>>{unsafe{let mut v:Vec<Vec<HWND>>=vec![];for h in docs(f){if !v.iter().any(|g|g.contains(&h)){v.push(tabs::group(h));}}v}}
pub(super) unsafe fn shown(g:&[HWND])->Option<HWND>{unsafe{g.iter().copied().find(|h|on(*h))}}
/// The other side of a split window.
pub(super) unsafe fn other(h:HWND)->Option<HWND>{unsafe{sides(root(h)).into_iter().filter(|g|!g.contains(&h)).find_map(|g|shown(&g))}}
/// First and last side: which ends of the row of tabs this document draws.
pub(super) unsafe fn ends(h:HWND)->(bool,bool){unsafe{let v=sides(root(h));match v.iter().position(|g|g.contains(&h)){Some(i)=>(i==0,i+1==v.len()),None=>(true,true)}}}
unsafe fn client(f:HWND)->(i32,i32,i32){unsafe{let mut r:RECT=std::mem::zeroed();GetClientRect(f,&mut r);(r.right,r.bottom,GetDpiForWindow(f).max(96) as i32)}}
/// Left edge and width of each side.
unsafe fn spans(f:HWND)->Vec<(i32,i32)>{unsafe{
    let (w,_,dpi)=client(f);if sides(f).len()<2{return vec![(0,w)];}let d=DIVIDER*dpi/96;let least=(SIDE*dpi/96).min((w-d)/2);let a=((w-d) as f32*with(f,|f|f.share).unwrap_or(0.5)).round() as i32;let a=a.clamp(least,(w-d-least).max(least));vec![(0,a),(a+d,w-d-a)]
}}
/// Where a document belongs in its frame.
pub(super) unsafe fn place(h:HWND,raise:bool){unsafe{
    let f=GetParent(h);let (_,hh,_)=client(f);if hh<=0{return;}let v=spans(f);let i=sides(f).iter().position(|g|g.contains(&h)).unwrap_or(0).min(v.len()-1);
    SetWindowPos(h,if raise{HWND_TOP}else{null_mut()},v[i].0,0,v[i].1,hh,SWP_NOACTIVATE|SWP_NOCOPYBITS|if raise{SWP_SHOWWINDOW}else{SWP_NOZORDER});
}}
pub(super) unsafe fn arrange(f:HWND){unsafe{
    if IsIconic(f)!=0{return;}let (w,h,_)=client(f);if let Some(s)=home_in(f){SetWindowPos(s,HWND_TOP,0,0,w,h,SWP_NOACTIVATE);}
    for g in sides(f){if let Some(d)=shown(&g){place(d,false);}}InvalidateRect(f,null(),0);
}}
pub(super) unsafe fn paint_now(h:HWND){unsafe{RedrawWindow(h,null(),null_mut(),RDW_INVALIDATE|RDW_UPDATENOW|RDW_ALLCHILDREN);}}
/// Put the start screen over the documents of a frame. They stay as they are below it.
pub(super) unsafe fn open_home(f:HWND)->bool{unsafe{
    let Some(s)=home() else{return false};let from=GetParent(s);if from!=f{ShowWindow(s,SW_HIDE);SetParent(s,f);if !from.is_null(){reap(from);}}
    let (w,h,_)=client(f);SetWindowPos(s,HWND_TOP,0,0,w,h,SWP_NOACTIVATE|SWP_SHOWWINDOW);paint_now(s);front(f);SetFocus(s);caption(f);RedrawWindow(f,null(),null_mut(),RDW_UPDATENOW|RDW_ALLCHILDREN);true
}}
pub(in crate::ui) unsafe fn open_home_first(h:HWND){unsafe{open_home(GetParent(h));}}
pub(super) unsafe fn adopt(h:HWND,f:HWND){unsafe{let old=GetParent(h);if old!=f{ShowWindow(h,SW_HIDE);SetParent(h,f);}}}
/// Remove a frame that has nothing left to show.
pub(super) unsafe fn reap(f:HWND){unsafe{
    if with(f,|_|()).is_none()||!docs(f).is_empty(){return;}
    if let Some(s)=home().filter(|s|GetParent(*s)==f){let next=FRAMES.with(|v|v.borrow().iter().map(|v|v.hwnd).collect::<Vec<_>>()).into_iter().find(|g|*g!=f&&!docs(*g).is_empty());match next{Some(g)=>{ShowWindow(s,SW_HIDE);SetParent(s,g);},None=>return}}
    DestroyWindow(f);
}}
/// Show the frame itself.
pub(super) unsafe fn front(f:HWND){unsafe{
    if cfg!(test){if IsWindowVisible(f)==0{ShowWindow(f,SW_SHOWNA);}return;}
    if IsIconic(f)!=0{ShowWindow(f,SW_RESTORE);}else if IsWindowVisible(f)==0{ShowWindow(f,SW_SHOW);}if GetForegroundWindow()!=f{SetForegroundWindow(f);}
}}
pub(super) unsafe fn caption(f:HWND){unsafe{let name=if home_in(f).is_some(){"Rust Office".to_owned()}else{match tabs::current().filter(|h|GetParent(*h)==f){Some(h)=>format!("{} - Rust Office",tabs::title(h)),None=>return}};SetWindowTextW(f,wide(&name).as_ptr());}}
/// Points on the outer edge or the empty part of the title row belong to the frame.
pub(in crate::ui) unsafe fn passes(h:HWND,lp:LPARAM)->bool{unsafe{let f=root(h);f!=h&&with(f,|_|()).is_some()&&loose(f)&&{let mut p=POINT{x:lp as i16 as i32,y:(lp>>16) as i16 as i32};ScreenToClient(f,&mut p);let (w,hh,dpi)=client(f);let e=8*dpi/96;p.x<e||p.y<e||p.x>=w-e||p.y>=hh-e}}}
pub(in crate::ui) unsafe fn framed(h:HWND)->bool{unsafe{root(h)!=h}}
pub(in crate::ui) fn is_full(f:HWND)->bool{with(f,|f|f.full.is_some()).unwrap_or(false)}
/// Whether the edges can be dragged.
unsafe fn loose(f:HWND)->bool{unsafe{IsZoomed(f)==0&&!is_full(f)}}
/// Cover the whole screen, or go back to the earlier place. Returns whether it is on now.
pub(in crate::ui) unsafe fn full_screen(f:HWND)->bool{unsafe{
    if let Some(w)=with(f,|f|f.full.take()).flatten(){SetWindowPlacement(f,&w);return false;}
    let mut w:WINDOWPLACEMENT=std::mem::zeroed();w.length=std::mem::size_of::<WINDOWPLACEMENT>() as u32;let mut mi:MONITORINFO=std::mem::zeroed();mi.cbSize=std::mem::size_of::<MONITORINFO>() as u32;
    if GetWindowPlacement(f,&mut w)==0||GetMonitorInfoW(MonitorFromWindow(f,MONITOR_DEFAULTTONEAREST),&mut mi)==0{return false;}
    // A maximised window keeps clear of the taskbar, so it becomes an ordinary one first.
    if IsZoomed(f)!=0{ShowWindow(f,SW_SHOWNOACTIVATE);}with(f,|f|f.full=Some(w));let r=mi.rcMonitor;SetWindowPos(f,null_mut(),r.left,r.top,r.right-r.left,r.bottom-r.top,SWP_NOZORDER|SWP_NOACTIVATE|SWP_FRAMECHANGED);is_full(f)
}}
// ---- two sides
pub(super) unsafe fn split(f:HWND)->bool{unsafe{sides(f).len()>1}}
/// Make room for two sides; a small window grows, within its screen.
pub(super) unsafe fn widen(f:HWND){unsafe{
    with(f,|f|f.share=0.5);let (w,_,dpi)=client(f);let need=(2*SIDE+DIVIDER+160)*dpi/96;if w>=need||IsZoomed(f)!=0{return;}
    let mut mi:MONITORINFO=std::mem::zeroed();mi.cbSize=std::mem::size_of::<MONITORINFO>() as u32;GetMonitorInfoW(MonitorFromWindow(f,MONITOR_DEFAULTTONEAREST),&mut mi);let m=mi.rcWork;let mut r:RECT=std::mem::zeroed();GetWindowRect(f,&mut r);let w=need.min(m.right-m.left);
    SetWindowPos(f,null_mut(),r.left.min(m.right-w).max(m.left),r.top,w,r.bottom-r.top,SWP_NOZORDER|SWP_NOACTIVATE);
}}
pub(super) fn together(f:HWND)->bool{with(f,|f|f.together).unwrap_or(false)}
pub(super) fn set_together(f:HWND,v:bool){with(f,|f|f.together=v);}
/// The other side follows when one is scrolled.
pub(super) unsafe fn follow(h:HWND,by:i32){unsafe{
    if by==0||FOLLOWS.with(|v|v.get())||!together(root(h)){return;}let Some(o)=other(h) else{return};let p=tabs::state(o);if p.is_null(){return;}FOLLOWS.with(|v|v.set(true));let to=(*p).view.scroll+by;pages::scroll_to(o,&mut *p,to);FOLLOWS.with(|v|v.set(false));
}}
unsafe fn divider(f:HWND)->Option<(i32,i32)>{unsafe{let v=spans(f);(v.len()>1&&home_in(f).is_none()).then(||(v[0].1,v[1].0-v[0].1))}}
unsafe extern "system" fn proc(f:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{unsafe{
    match msg{
        WM_NCCALCSIZE if wp!=0=>{if IsZoomed(f)!=0{let q=&mut *(lp as *mut NCCALCSIZE_PARAMS);let mut mi:MONITORINFO=std::mem::zeroed();mi.cbSize=std::mem::size_of::<MONITORINFO>() as u32;if GetMonitorInfoW(MonitorFromWindow(f,MONITOR_DEFAULTTONEAREST),&mut mi)!=0{q.rgrc[0]=mi.rcWork;}}0},
        WM_NCHITTEST=>{let mut p=POINT{x:lp as i16 as i32,y:(lp>>16) as i16 as i32};ScreenToClient(f,&mut p);let (w,h,dpi)=client(f);let e=8*dpi/96;
            if loose(f){let (l,r,t,b)=(p.x<e,p.x>=w-e,p.y<e,p.y>=h-e);let v=if t&&l{HTTOPLEFT}else if t&&r{HTTOPRIGHT}else if b&&l{HTBOTTOMLEFT}else if b&&r{HTBOTTOMRIGHT}else if l{HTLEFT}else if r{HTRIGHT}else if t{HTTOP}else if b{HTBOTTOM}else{0};if v!=0{return v as isize;}}
            if divider(f).is_some_and(|d|p.x>=d.0&&p.x<d.0+d.1){HTCLIENT as isize}else{HTCAPTION as isize}},
        WM_GETMINMAXINFO=>{let q=&mut *(lp as *mut MINMAXINFO);let dpi=GetDpiForWindow(f).max(96) as i32;q.ptMinTrackSize.x=if with(f,|_|()).is_some()&&split(f){2*SIDE+DIVIDER}else{MIN_WIDTH}*dpi/96;q.ptMinTrackSize.y=600*dpi/96;0},
        WM_SIZE=>{if wp!=SIZE_MINIMIZED as usize{arrange(f);}0},
        WM_DPICHANGED=>{let r=&*(lp as *const RECT);SetWindowPos(f,null_mut(),r.left,r.top,r.right-r.left,r.bottom-r.top,SWP_NOZORDER|SWP_NOACTIVATE);0},
        WM_SYSCOMMAND if is_full(f)&&matches!(wp&0xfff0,0xf010|0xf000)=>0,
        WM_SYSCOMMAND if is_full(f)&&matches!(wp&0xfff0,0xf030|0xf120)&&IsIconic(f)==0=>{full_screen(f);0},
        WM_ERASEBKGND=>1,
        WM_PAINT=>{let mut ps:PAINTSTRUCT=std::mem::zeroed();let dc=BeginPaint(f,&mut ps);let dark=docs(f).first().map(|h|(*tabs::state(*h)).dark);let t=theme(dark.unwrap_or(false));let b=CreateSolidBrush(rgb(t.chrome));FillRect(dc,&ps.rcPaint,b);DeleteObject(b);
            if let Some((x,w))=divider(f){let (_,h,dpi)=client(f);let b=CreateSolidBrush(rgb(t.edge));let n=36*dpi/96;FillRect(dc,&RECT{left:x+w/2-dpi/96,top:(h-n)/2,right:x+w/2+dpi/96,bottom:(h+n)/2},b);DeleteObject(b);}EndPaint(f,&ps);0},
        WM_SETCURSOR if wp as HWND==f&&lp as u16 as u32==HTCLIENT=>{SetCursor(LoadCursorW(null_mut(),if divider(f).is_some(){IDC_SIZEWE}else{IDC_ARROW}));1},
        WM_LBUTTONDOWN if divider(f).is_some()=>{with(f,|f|f.grab=true);SetCapture(f);0},
        WM_LBUTTONDBLCLK=>0,
        WM_MOUSEMOVE if with(f,|f|f.grab)==Some(true)=>{let (w,_,_)=client(f);with(f,|v|v.share=((lp as i16) as f32/w.max(1) as f32).clamp(0.1,0.9));arrange(f);paint_now(f);0},
        WM_LBUTTONUP|WM_CAPTURECHANGED=>{if with(f,|f|std::mem::take(&mut f.grab))==Some(true)&&msg==WM_LBUTTONUP{ReleaseCapture();}0},
        WM_ACTIVATE=>{if wp&0xffff==0{let now=GetFocus();if IsChild(f,now)!=0{with(f,|f|f.focus=now);}return 0;}SetFocus(f);0},
        WM_SETFOCUS=>{let old=with(f,|f|f.focus).unwrap_or(null_mut());let back=home_in(f).or_else(||tabs::current().filter(|h|GetParent(*h)==f&&on(*h)).and_then(|h|things::text_edit(&*tabs::state(h)))).or_else(||(IsWindow(old)!=0&&IsChild(f,old)!=0&&IsWindowVisible(old)!=0).then_some(old)).or_else(||tabs::current().filter(|h|GetParent(*h)==f).or_else(||sides(f).iter().find_map(|g|shown(g))).map(|h|(*tabs::state(h)).edit));if let Some(h)=back{SetFocus(h);}0},
        WM_EXITSIZEMOVE=>{tabs::moved(f);0},
        WM_COPYDATA=>home().map_or(0,|h|SendMessageW(h,msg,wp,lp)),
        WM_CLOSE=>{if tabs::close_frame(f){let more=!tabs::all().is_empty();let s=home();if !more&&let Some(s)=s{DestroyWindow(s);}if more{reap(f);}else if IsWindow(f)!=0{DestroyWindow(f);}}0},
        WM_NCDESTROY=>{let _=FRAMES.try_with(|v|v.borrow_mut().retain(|v|v.hwnd!=f));DefWindowProcW(f,msg,wp,lp)},
        _=>DefWindowProcW(f,msg,wp,lp)
    }
}}
#[cfg(test)]mod full_tests{use super::*;
#[test]fn full_screen_and_back(){unsafe{
    let h=super::super::create(null_mut(),false,None,false);let p=tabs::state(h);let f=root(h);let place=||{let mut r:RECT=std::mem::zeroed();GetWindowRect(f,&mut r);(r.left,r.top,r.right,r.bottom)};let old=place();
    let mut mi:MONITORINFO=std::mem::zeroed();mi.cbSize=std::mem::size_of::<MONITORINFO>() as u32;GetMonitorInfoW(MonitorFromWindow(f,MONITOR_DEFAULTTONEAREST),&mut mi);let m=mi.rcMonitor;
    assert!(full_screen(f)&&is_full(f));assert_eq!(place(),(m.left,m.top,m.right,m.bottom));let (w,hh,_)=client(f);assert_eq!((w,hh),(m.right-m.left,m.bottom-m.top),"the page area covers the screen");
    let hit=SendMessageW(f,WM_NCHITTEST,0,((m.top as u16 as isize)<<16)|m.left as u16 as isize);assert_ne!(hit as u32,HTTOPLEFT,"no edge to drag");
    assert!(!full_screen(f)&&!is_full(f));// Windows moves a test window that was outside all screens back onto one.
    let new=place();assert_eq!((new.2-new.0,new.3-new.1),(old.2-old.0,old.3-old.1));(*p).dirty=false;DestroyWindow(h);
}}}

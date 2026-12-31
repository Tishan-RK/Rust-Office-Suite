//! Sound and video on slides: putting them there, how they start, and the small bar that plays them,
//! in the window as well as in the show.
use super::*;use crate::media::{self,Clip,Player};
/// What is wanted of a clip: 0 insert, 1 play, 2 start, 3 again and again, 4 hidden, 5 volume,
/// 6 cut, 7 across slides, 8 whole screen, 9 cover picture, 10 save as, 11 other file.
pub(in crate::ui::editor) const TOOLS:&[(Cmd,&str)]=&[(Cmd::Sl(Sl::Clip(1)),"Play"),(Cmd::Sl(Sl::Clip(2)),"Start"),(Cmd::Sl(Sl::Clip(5)),"Volume")];
const FILTER:&str="Video and sound\0*.mp4;*.m4v;*.mov;*.wmv;*.avi;*.mkv;*.mpg;*.mpeg;*.webm;*.3gp;*.mp3;*.wav;*.m4a;*.wma;*.aac;*.flac;*.aif;*.aiff;*.mid;*.midi;*.ogg\0All files\0*.*\0\0";
struct Stage{deck:HWND,cp:i32,player:Player,view:HWND,place:RECT,show:bool,clip:Clip,pressed:bool,dark:bool}
fn clip_of(s:&State)->Option<(i32,Arc<Object>)>{s.things.pick.as_ref().filter(|k|k.object.tag.media.is_some()).map(|k|(k.cp,k.object.clone()))}
pub(in crate::ui::editor) fn chosen(s:&State)->Option<&Clip>{s.things.pick.as_ref()?.object.tag.media.as_deref()}
unsafe fn stage(h:HWND)->Option<&'static mut Stage>{unsafe{if h.is_null()||IsWindow(h)==0{return None;}let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Stage;if p.is_null(){None}else{Some(&mut *p)}}}
unsafe extern "system" fn view_proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{unsafe{match msg{WM_NCHITTEST=>-1,WM_ERASEBKGND=>1,WM_PAINT=>{let mut ps:PAINTSTRUCT=std::mem::zeroed();BeginPaint(h,&mut ps);EndPaint(h,&ps);if let Some(q)=stage(GetWindowLongPtrW(h,GWLP_USERDATA) as HWND){if q.player.state()==0{let dc=GetDC(h);let mut r:RECT=std::mem::zeroed();GetClientRect(h,&mut r);PatBlt(dc,0,0,r.right,r.bottom,BLACKNESS);ReleaseDC(h,dc);}else{q.player.refresh();}}0}_=>DefWindowProcW(h,msg,wp,lp)}}}
/// Button, track and time in the bar, in its own pixels.
fn bar(w:i32,z:i32)->(RECT,RECT,RECT){let u=|v:i32|v*z/96;(RECT{left:u(2),top:0,right:u(34),bottom:u(32)},RECT{left:u(40),top:u(4),right:(w-u(104)).max(u(50)),bottom:u(28)},RECT{left:w-u(98),top:0,right:w-u(8),bottom:u(32)})}
unsafe extern "system" fn proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{unsafe{
    if msg==WM_NCCREATE{SetWindowLongPtrW(h,GWLP_USERDATA,(*(lp as *const CREATESTRUCTW)).lpCreateParams as isize);return DefWindowProcW(h,msg,wp,lp);}let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Stage;if p.is_null(){return DefWindowProcW(h,msg,wp,lp);}let q=&mut *p;let z=(GetDpiForWindow(h) as i32).max(96);let mut c:RECT=std::mem::zeroed();GetClientRect(h,&mut c);let (button,track,time)=bar(c.right,z);let x=lp as i16 as i32;
    let seek=|q:&mut Stage|{let all=q.player.at().1;let k=((x-track.left) as f32/(track.right-track.left).max(1) as f32).clamp(0.0,1.0);q.player.seek((all as f32*k) as u32);InvalidateRect(h,null(),0);};
    match msg{
        WM_ERASEBKGND=>1,
        WM_PAINT=>{let mut ps:PAINTSTRUCT=std::mem::zeroed();let to=BeginPaint(h,&mut ps);let dc=CreateCompatibleDC(to);let bmp=CreateCompatibleBitmap(to,c.right,c.bottom);let old=SelectObject(dc,bmp);let d=Canvas{dc,dpi:z};let v=|p:i32|p*96/z;let (ground,ink,low,mark)=if q.dark{(0x202226,0xf5f5f7,0x4b4e57,0x6aa5ff)}else{(0xf7f8fa,0x1d1d1f,0xc9ccd4,0x2563d9)};d.box_fill(0,0,v(c.right)+1,v(c.bottom)+1,ground,0);
            d.icon(v(button.left),v(button.top),32,32,if q.player.plays(){0xE769}else{0xE768},14,ink);let (now,all)=q.player.at();let w=v(track.right-track.left);let done=if all>0{(w as i64*now as i64/all as i64) as i32}else{0};d.box_fill(v(track.left),14,w,4,low,2);d.box_fill(v(track.left),14,done,4,mark,2);d.box_fill(v(track.left)+done-5,11,10,10,mark,5);
            d.text(v(time.left),0,v(time.right-time.left),32,&format!("{} / {}",media::clock(now),media::clock(all)),12,ink,400,DT_RIGHT);BitBlt(to,0,0,c.right,c.bottom,dc,0,0,SRCCOPY);SelectObject(dc,old);DeleteObject(bmp);DeleteDC(dc);EndPaint(h,&ps);0}
        WM_LBUTTONDOWN|WM_LBUTTONDBLCLK=>{if x<track.left{q.player.toggle();InvalidateRect(h,null(),0);}else if x<=track.right{q.pressed=true;SetCapture(h);seek(q);}0}
        WM_MOUSEMOVE=>{if q.pressed{seek(q);}0}WM_LBUTTONUP=>{q.pressed=false;ReleaseCapture();0}WM_SETCURSOR=>{SetCursor(LoadCursorW(null_mut(),IDC_HAND));1}
        WM_TIMER=>{q.player.step();if q.show{if q.player.over{DestroyWindow(h);return 0;}
                let mut at:POINT=std::mem::zeroed();GetCursorPos(&mut at);let up=GetParent(h);ScreenToClient(up,&mut at);let mut b:RECT=std::mem::zeroed();GetWindowRect(h,&mut b);let mut s=POINT{x:b.left,y:b.top};ScreenToClient(up,&mut s);let inside=|r:&RECT|at.x>=r.left&&at.x<r.right&&at.y>=r.top&&at.y<r.bottom;let near=(!q.clip.hide||q.clip.video)&&(q.view.is_null()||IsWindowVisible(q.view)!=0)&&(inside(&q.place)||inside(&RECT{left:s.x,top:s.y,right:s.x+c.right,bottom:s.y+c.bottom})||q.pressed);if near!=(IsWindowVisible(h)!=0){ShowWindow(h,if near{SW_SHOWNA}else{SW_HIDE});}}
            else{let p=tabs::state(q.deck);let stays=!p.is_null()&&clip_of(&*p).is_some_and(|k|k.0==q.cp&&spot(q.deck,&*p,&k.1).is_some_and(|r|same(&r,&q.place)));if !stays{DestroyWindow(h);return 0;}}
            InvalidateRect(h,null(),0);0}
        WM_DESTROY=>{SetWindowLongPtrW(h,GWLP_USERDATA,0);let v=q.view;drop(Box::from_raw(p));if !v.is_null()&&IsWindow(v)!=0{DestroyWindow(v);}0}
        _=>DefWindowProcW(h,msg,wp,lp)}
}}
fn same(a:&RECT,b:&RECT)->bool{(a.left,a.top,a.right,a.bottom)==(b.left,b.top,b.right,b.bottom)}
unsafe fn spot(hwnd:HWND,s:&State,o:&Object)->Option<RECT>{unsafe{let (x,y,k)=pages::sheet_place(hwnd,s,s.view.active)?;let at=|v:f32|v.round() as i32;Some(RECT{left:at(x+o.place.x as f32*k),top:at(y+o.place.y as f32*k),right:at(x+(o.place.x+o.w) as f32*k),bottom:at(y+(o.place.y+o.h) as f32*k)})}}
/// Start to play at a place of a window.
pub(super) unsafe fn begin(parent:HWND,deck:HWND,cp:i32,clip:&Clip,place:RECT,show:bool,dark:bool)->Res<HWND>{unsafe{
    let i=GetModuleHandleW(null());let (a,b)=(wide("RustOfficeClipView"),wide("RustOfficeClip"));RegisterClassW(&WNDCLASSW{lpfnWndProc:Some(view_proc),hInstance:i,lpszClassName:a.as_ptr(),..std::mem::zeroed()});RegisterClassW(&WNDCLASSW{lpfnWndProc:Some(proc),hInstance:i,lpszClassName:b.as_ptr(),..std::mem::zeroed()});
    let mut c:RECT=std::mem::zeroed();GetClientRect(parent,&mut c);let mut place=place;if show&&clip.full&&clip.video{place=c;}let z=(GetDpiForWindow(parent) as i32).max(96);
    let view=if clip.video{CreateWindowExW(0,a.as_ptr(),null(),WS_CHILD|WS_CLIPSIBLINGS,place.left,place.top,(place.right-place.left).max(1),(place.bottom-place.top).max(1),parent,null_mut(),i,null())}else{null_mut()};
    let mut player=match Player::new(clip,view){std::result::Result::Ok(p)=>p,Err(e)=>{if !view.is_null(){DestroyWindow(view);}return Err(e);}};let high=32*z/96;let w=(place.right-place.left).max(280*z/96).min((c.right-8).max(60));let x=place.left.min(c.right-w-4).max(4);let y=if place.bottom+high+4<=c.bottom{place.bottom+4}else{(c.bottom-high-4).min(place.bottom-high-4).max(0)};
    player.play();let p=Box::into_raw(Box::new(Stage{deck,cp,player,view,place,show,clip:clip.clone(),pressed:false,dark}));let h=CreateWindowExW(0,b.as_ptr(),wide("Player").as_ptr(),WS_CHILD|WS_CLIPSIBLINGS,x,y,w,high,parent,null_mut(),i,p as *const c_void);if h.is_null(){drop(Box::from_raw(p));if !view.is_null(){DestroyWindow(view);}return Err(bad("The player could not be opened."));}
    if !view.is_null(){SetWindowLongPtrW(view,GWLP_USERDATA,h as isize);ShowWindow(view,SW_SHOWNA);}if !show{ShowWindow(h,SW_SHOWNA);}SetWindowPos(h,HWND_TOP,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);SetTimer(h,1,60,None);std::result::Result::Ok(h)
}}
pub(super) unsafe fn toggle(h:HWND){unsafe{if let Some(q)=stage(h){q.player.toggle();InvalidateRect(h,null(),0);}}}
/// Hide and stop while the screen is black.
pub(super) unsafe fn cover(h:HWND,on:bool){unsafe{if let Some(q)=stage(h){if on{q.player.pause();ShowWindow(h,SW_HIDE);}else{q.player.play();}if !q.view.is_null(){ShowWindow(q.view,if on{SW_HIDE}else{SW_SHOWNA});}}}}
#[cfg(test)]pub(super) unsafe fn at(h:HWND)->Option<(u32,u32,bool)>{unsafe{stage(h).map(|q|{let a=q.player.at();(a.0,a.1,q.player.plays())})}}
/// The bar that plays in this window, when there is one.
pub(super) unsafe fn playing(hwnd:HWND)->HWND{unsafe{FindWindowExW(hwnd,null_mut(),wide("RustOfficeClip").as_ptr(),null())}}
fn picture_of(png:&[u8])->Kind{Kind::Picture(Picture{source:objects::keep(png),crop:[0;4],light:0,contrast:0,gray:false,line:Line{on:false,..Line::default()},shape:String::new(),shadow:false})}
pub(in crate::ui::editor) unsafe fn insert_clip(hwnd:HWND,s:&mut State,path:&Path)->Res<()>{unsafe{
    let video=media::sort_of(path).ok_or_else(||bad("This is not a video or sound that can be inserted."))?;if fs::metadata(path)?.len()>200*1024*1024{return Err(bad("Videos and sounds can be up to 200 MB, because they become part of the presentation."));}
    let ext=path.extension().map(|e|e.to_string_lossy().to_lowercase()).unwrap_or_default();let file=media::keep(Arc::new(fs::read(path)?),&ext);let (long,cover)=media::look(file,video,None)?;let clip=Clip{file,video,loud:80,long,..Clip::default()};
    let mut o=if let Some(png)=&cover{picture(png)?}else{let z=s.setup.width/16;Object::new(z,z,picture_of(&media::speaker()?))};o.tag.media=Some(Box::new(clip));o.alt=path.file_stem().map(|n|n.to_string_lossy().into_owned()).unwrap_or_default();
    if video{insert(hwnd,s,o)?;}else{o.place=Place{wrap:FRONT,x:(s.setup.width-o.w)/2,y:(s.setup.height-o.h)/2,..Place::default()};add(hwnd,s,vec![o],true)?;}s.status=format!("{} · {}. It starts when you click it in the show; \u{201c}Start\u{201d} changes that.",if video{"Video"}else{"Sound"},media::clock(long));ok()
}}
pub(super) unsafe fn act(hwnd:HWND,p:*mut State,what:u8)->Res<()>{unsafe{
    let s=&mut *p;if what==0{let Some(path)=protect::pick(hwnd,false,"","mp4",FILTER) else{return ok()};return insert_clip(hwnd,s,&path);}
    let (cp,o)=clip_of(s).ok_or_else(||bad("Select a video or a sound first."))?;let clip=(**o.tag.media.as_ref().unwrap()).clone();let cmd=Cmd::Sl(Sl::Clip(what));let mut n=(*o).clone();let c=n.tag.media.as_mut().unwrap();let mut say=String::new();
    match what{
        1=>{let h=playing(hwnd);if !h.is_null(){toggle(h);return ok();}let r=spot(hwnd,s,&o).ok_or_else(||bad("The slide is not shown."))?;begin(hwnd,hwnd,cp,&clip,r,false,s.dark)?;return ok();}
        2=>{let Some(k)=dropdown::simple(hwnd,&["When it is clicked","By itself, with the slide","With the next click anywhere"],Some(clip.how as usize),Some(cmd)) else{return ok()};c.how=k as u8;say=["It starts when it is clicked.","It starts together with the slide.","It starts with the next click."][k].into();}
        3=>{c.again=!c.again;say=if c.again{"It is repeated until the slide changes."}else{"It plays once."}.into();}
        4=>{c.hide=!c.hide;if c.hide&&c.how==0{c.how=1;}say=if c.hide{"It is not seen in the show, except while a video plays. It starts by itself."}else{"It is seen in the show."}.into();}
        5=>{let l=[100u8,80,60,40,20,0];let Some(k)=dropdown::simple(hwnd,&["100%","80%","60%","40%","20%","No sound"],l.iter().position(|v|*v==clip.loud),Some(cmd)) else{return ok()};c.loud=l[k];if let Some(q)=stage(playing(hwnd)){q.player.volume(l[k]);}}
        6=>{let long=if clip.long>0{clip.long}else{media::look(clip.file,false,None)?.0};c.long=long;let t=|v:u32|format!("{}",v as f64/1000.0);let Some(v)=forms::ask(hwnd,"Cut",&format!("In seconds. The whole file has {} seconds.",t(long)),&[Field::Line("Start at",t(clip.cut.0)),Field::Line("End at",t(long-clip.cut.1.min(long)))]) else{return ok()};
            let f=|t:&str|t.trim().replace(',',".").parse::<f64>().ok().filter(|v|*v>=0.0).map(|v|(v*1000.0).round() as u32);let (Some(a),Some(b))=(f(&v[0]),f(&v[1])) else{return Err(bad("Enter two times in seconds."))};if a+100>b||b>long+1{return Err(bad("The end has to come after the start and lie inside the file."));}c.cut=(a,long.saturating_sub(b));c.new|=c.cut!=clip.cut;say=format!("Plays {} of {}.",media::clock(b-a),media::clock(long));}
        7=>{c.across=!c.across;say=if c.across{"It goes on when the slide changes."}else{"It ends with the slide."}.into();}
        8=>{if !clip.video{return Err(bad("A sound has no picture."));}c.full=!c.full;say=if c.full{"It fills the screen while it plays."}else{"It plays in its place on the slide."}.into();}
        9=>{let at=stage(playing(hwnd)).map(|q|q.player.at().0+clip.cut.0);let list:&[&str]=if clip.video{&["The picture shown now","A picture from a file"]}else{&["The loudspeaker","A picture from a file"]};let Some(k)=dropdown::simple(hwnd,list,None,Some(cmd)) else{return ok()};
            let png=if k==1{let Some(f)=picture_dialog(hwnd) else{return ok()};objects::to_png(&fs::read(f)?)?}else if clip.video{media::look(clip.file,true,Some(at.unwrap_or(clip.cut.0)))?.1.ok_or_else(||bad("There is no picture at this place."))?}else{media::speaker()?};if let Kind::Picture(q)=&mut n.kind{q.source=objects::keep(&png);q.crop=[0;4];}say="Shown while it does not play.".into();}
        10=>{let (b,ext)=media::file(clip.file).ok_or_else(||bad("The file of this clip is missing."))?;let Some(f)=protect::pick(hwnd,true,&format!("{}.{ext}",if o.alt.is_empty()||o.alt.len()>60{if clip.video{"Video"}else{"Sound"}}else{&o.alt}.replace(['\\','/',':','*','?','"','<','>','|','\n'],"")),&ext,&format!("{0}\0*.{ext}\0All files\0*.*\0\0",ext.to_uppercase())) else{return ok()};docx::atomic_write(&f,&b)?;s.status=format!("Saved as {}",f.display());return ok();}
        _=>{let Some(f)=protect::pick(hwnd,false,"","mp4",FILTER) else{return ok()};if media::sort_of(&f)!=Some(clip.video){return Err(bad(if clip.video{"Choose a video."}else{"Choose a sound."}));}if fs::metadata(&f)?.len()>200*1024*1024{return Err(bad("Videos and sounds can be up to 200 MB."));}let ext=f.extension().map(|e|e.to_string_lossy().to_lowercase()).unwrap_or_default();c.file=media::keep(Arc::new(fs::read(&f)?),&ext);let l=media::look(c.file,clip.video,None)?;c.long=l.0;c.cut=(0,0);c.new=true;if let (Some(png),Kind::Picture(q))=(l.1,&mut n.kind){let (w,h)=docx::pictures::dimensions(&png)?;q.source=objects::keep(&png);q.crop=[0;4];n.h=(n.w as i64*h as i64/w.max(1) as i64).clamp(200,31000) as i32;}}
    }
    if o.tag.kept&&n.tag.media.as_ref().is_some_and(|c|c.new){return Err(bad("This clip can be played and moved, but not cut or replaced."));}
    let h=playing(hwnd);if !h.is_null()&&matches!(what,3|6|9|11){DestroyWindow(h);}things::put(hwnd,s,cp,n)?;if !say.is_empty(){s.status=say;}ok()
}}
pub(super) fn on(s:&State,what:u8)->bool{chosen(s).is_some_and(|c|match what{3=>c.again,4=>c.hide,7=>c.across,8=>c.full,_=>false})}

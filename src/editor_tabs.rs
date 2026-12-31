//! Document tabs. Each document is a child window of a frame (see `editor_frame`);
//! a group is one row of tabs, with only the chosen one switched on. A frame with
//! two groups shows them side by side.
use super::*;
use std::cell::{Cell,RefCell};
thread_local!{static GROUPS:RefCell<Vec<Vec<HWND>>>=const{RefCell::new(vec![])};static RECENT:Cell<HWND>=const{Cell::new(null_mut())};}
pub(super) const STRIP:i32=40;
/// The sign and colour of each kind of file.
pub(in crate::ui) fn sign_of(m:Module)->u16{match m{Module::Documents=>0xE8A5,Module::Presentations=>0xE8A1,Module::Spreadsheets=>0xE80A,Module::Pdf=>0xEA90}}
pub(in crate::ui) fn tint(m:Module,dark:bool)->u32{match (m,dark){(Module::Documents,false)=>0x1f5fbf,(Module::Documents,true)=>0x86b4f7,(Module::Presentations,false)=>0xc8622e,(Module::Presentations,true)=>0xf0a07a,(Module::Spreadsheets,false)=>0x2c8a57,(Module::Spreadsheets,true)=>0x7fcfa2,(Module::Pdf,false)=>0xc4182f,(Module::Pdf,true)=>0xf58a97}}
const FIRST:i32=98;
pub(super) unsafe fn state(hwnd:HWND)->*mut State{unsafe{GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State}}
pub(super) fn group(hwnd:HWND)->Vec<HWND>{GROUPS.with(|g|g.borrow().iter().find(|g|g.contains(&hwnd)).cloned()).unwrap_or_else(||vec![hwnd])}
pub(super) fn all()->Vec<HWND>{GROUPS.try_with(|g|g.borrow().iter().flatten().copied().collect()).unwrap_or_default()}
/// The document used last, if any is open.
pub(super) fn current()->Option<HWND>{let r=RECENT.with(|r|r.get());let v=all();if v.contains(&r){Some(r)}else{v.first().copied()}}
pub(super) fn used(hwnd:HWND){RECENT.with(|r|r.set(hwnd));}
fn take(hwnd:HWND)->Option<HWND>{GROUPS.with(|g|{let mut g=g.borrow_mut();let i=g.iter().position(|g|g.contains(&hwnd))?;let at=g[i].iter().position(|h|*h==hwnd)?;g[i].remove(at);let next=g[i].get(at).or(g[i].last()).copied();if g[i].is_empty(){g.remove(i);}next})}
pub(super) fn register(hwnd:HWND){GROUPS.with(|g|g.borrow_mut().push(vec![hwnd]));}
/// Put a window into the group of another one, after it unless a place is given.
pub(super) fn join(hwnd:HWND,with:HWND,at:Option<usize>){if hwnd==with{return;}take(hwnd);GROUPS.with(|g|{let mut g=g.borrow_mut();if let Some(t)=g.iter_mut().find(|t|t.contains(&with)){let i=at.unwrap_or_else(||t.iter().position(|h|*h==with).unwrap_or(0)+1).min(t.len());t.insert(i,hwnd);}else{g.push(vec![hwnd]);}});}
pub(super) unsafe fn title(hwnd:HWND)->String{unsafe{let p=state(hwnd);if p.is_null(){return String::new();}(*p).path.as_ref().and_then(|p|p.file_name()).map(|n|n.to_string_lossy().into_owned()).unwrap_or_else(||(*p).name.clone())}}
/// "Untitled", "Untitled 2" and so on, whichever is free.
pub(super) unsafe fn free_name()->String{unsafe{let used:Vec<String>=all().into_iter().map(|h|title(h)).collect();(1..).map(|i|if i==1{"Untitled".to_owned()}else{format!("Untitled {i}")}).find(|n|!used.contains(n)).unwrap()}}
/// Documents of the frame that shows the start screen, and the one used last there.
pub(super) fn at_home()->Vec<HWND>{unsafe{frame::home().filter(|h|frame::on(*h)).map_or(vec![],|h|frame::docs(GetParent(h)))}}
pub(super) fn home_last()->Option<HWND>{let v=at_home();current().filter(|h|v.contains(h)).or_else(||v.iter().copied().find(|h|unsafe{frame::on(*h)})).or(v.first().copied())}
/// Bring a document to the front of its row. It is painted on top of what was
/// there before that goes away, so there is never an empty moment.
pub(super) unsafe fn activate(hwnd:HWND){unsafe{
    let f=GetParent(hwnd);let old:Vec<HWND>=group(hwnd).into_iter().filter(|h|*h!=hwnd&&frame::on(*h)).collect();let home=frame::home_in(f);used(hwnd);let p=state(hwnd);if p.is_null(){return;}
    if home.is_some(){for g in frame::sides(f){if let Some(h)=frame::shown(&g).filter(|_|!g.contains(&hwnd)){frame::place(h,true);frame::paint_now(h);}}}
    frame::place(hwnd,true);layout(hwnd,&mut *p);frame::paint_now(hwnd);for h in old{ShowWindow(h,SW_HIDE);}if let Some(h)=home{ShowWindow(h,SW_HIDE);}
    frame::front(f);SetFocus(if pages::live(&*p){typing_place(&*p)}else{hwnd});frame::caption(f);RedrawWindow(f,null(),null_mut(),RDW_UPDATENOW|RDW_ALLCHILDREN);
}}
/// The start screen covers the documents of this frame.
pub(super) unsafe fn to_start(hwnd:HWND){unsafe{used(hwnd);frame::open_home(GetParent(hwnd));}}
/// Give a tab its own window. The rest of its row stays where it was.
pub(super) unsafe fn detach(hwnd:HWND,place:Option<RECT>)->bool{unsafe{
    let f=GetParent(hwnd);if frame::docs(f).len()<2{return false;}let mut w:WINDOWPLACEMENT=std::mem::zeroed();w.length=std::mem::size_of::<WINDOWPLACEMENT>() as u32;GetWindowPlacement(f,&mut w);let mut r:RECT=std::mem::zeroed();GetWindowRect(f,&mut r);if IsZoomed(f)!=0{r=w.rcNormalPosition;}
    let t=place.unwrap_or(RECT{left:r.left+36,top:r.top+36,right:r.right+36,bottom:r.bottom+36});let to=frame::new(Some(t),(*state(hwnd)).dark);if to.is_null(){return false;}
    let next=if frame::on(hwnd){group(hwnd).into_iter().skip_while(|h|*h!=hwnd).nth(1).or_else(||group(hwnd).into_iter().rfind(|h|*h!=hwnd))}else{None};if let Some(n)=next{activate(n);}
    take(hwnd);register(hwnd);frame::adopt(hwnd,to);frame::arrange(f);activate(hwnd);refresh();true
}}
/// Add all documents of a window to the row of another one.
pub(super) unsafe fn merge(hwnd:HWND,into:HWND,at:Option<usize>){unsafe{
    let (from,to)=(GetParent(hwnd),GetParent(into));let list=if from==to{group(hwnd)}else{frame::docs(from)};if list.contains(&into){return;}let base=at.unwrap_or(group(into).len());
    for (i,h) in list.iter().enumerate(){ShowWindow(*h,SW_HIDE);frame::adopt(*h,to);join(*h,into,Some(base+i));}if from!=to{frame::reap(from);}frame::arrange(to);activate(hwnd);refresh();
}}
pub(super) unsafe fn merge_all(hwnd:HWND){unsafe{let to=GetParent(hwnd);let mut old=vec![];for h in all(){if !group(hwnd).contains(&h){let from=GetParent(h);ShowWindow(h,SW_HIDE);frame::adopt(h,to);join(h,hwnd,Some(usize::MAX));if from!=to{old.push(from);}}}for f in old{frame::reap(f);}frame::arrange(to);activate(hwnd);refresh();}}
/// Show another document next to this one, in the same window.
pub(super) unsafe fn split(hwnd:HWND,other:HWND){unsafe{
    if hwnd==other{return;}let (f,from)=(GetParent(hwnd),GetParent(other));if frame::split(f){unite(hwnd);}
    if frame::on(other)&&let Some(n)=group(other).into_iter().find(|h|*h!=other){activate(n);}
    take(other);frame::adopt(other,f);GROUPS.with(|g|{let mut g=g.borrow_mut();let i=g.iter().position(|g|g.contains(&hwnd)).map_or(g.len(),|i|i+1);g.insert(i,vec![other]);});if from!=f{frame::reap(from);if IsWindow(from)!=0{frame::arrange(from);}}
    frame::widen(f);activate(hwnd);frame::arrange(f);activate(other);activate(hwnd);refresh();
}}
/// Back to one row of tabs.
pub(super) unsafe fn unite(hwnd:HWND){unsafe{let f=GetParent(hwnd);for h in frame::docs(f){if !group(hwnd).contains(&h){ShowWindow(h,SW_HIDE);join(h,hwnd,Some(usize::MAX));}}frame::set_together(f,false);frame::arrange(f);activate(hwnd);refresh();}}
/// The button: ends the split, or asks what to show when there is a choice.
pub(super) unsafe fn side_by_side(hwnd:HWND)->io::Result<()>{unsafe{
    if frame::split(GetParent(hwnd)){unite(hwnd);return std::result::Result::Ok(());}
    let list:Vec<HWND>=all().into_iter().filter(|h|*h!=hwnd).collect();if let [one]=list[..]{split(hwnd,one);return std::result::Result::Ok(());}
    let names:Vec<String>=list.iter().map(|h|title(*h)).chain(["Open a file\u{2026}".into(),"New document".into(),"New presentation".into(),"New spreadsheet".into()]).collect();let Some(n)=dropdown::simple(hwnd,&names.iter().map(String::as_str).collect::<Vec<_>>(),None,Some(Cmd::SideBySide)) else{return std::result::Result::Ok(())};
    let other=if let Some(h)=list.get(n){*h}else if n==list.len(){let Some(path)=dialog(hwnd,false,"") else{return std::result::Result::Ok(())};match find_open(&path).filter(|h|*h!=hwnd){Some(h)=>h,None=>{let h=in_tab(hwnd,true,|s|open_input(s,&path))?;record((*state(h)).owner,&path);h}}}else{let kind=(n-list.len()-1) as u8;in_tab(hwnd,true,|s|fresh(s,kind,0))?};
    split(hwnd,other);std::result::Result::Ok(())
}}
pub(super) unsafe fn refresh(){unsafe{for h in all(){InvalidateRect(h,null(),0);}}}
/// Close a document for good. Its neighbour takes over, or the start screen returns.
unsafe fn destroy(hwnd:HWND){unsafe{
    let f=GetParent(hwnd);let visible=frame::on(hwnd);let next=take(hwnd);let quiet=QUIT.with(|q|q.get());let home=frame::home_in(f).is_some();
    if quiet{DestroyWindow(hwnd);return;}
    if visible&&let Some(n)=next{if home{frame::place(n,false);ShowWindow(n,SW_SHOWNA);if let Some(h)=frame::home_in(f){SetWindowPos(h,HWND_TOP,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);}}else{activate(n);}}
    else if frame::docs(f).is_empty()&&!home&&!all().iter().any(|h|GetParent(*h)!=f){frame::open_home(f);}
    DestroyWindow(hwnd);if frame::docs(f).is_empty(){if !home||!all().is_empty(){frame::reap(f);}}else{frame::arrange(f);if next.is_none()&&!home&&let Some(h)=frame::docs(f).into_iter().find(|h|frame::on(*h)){activate(h);}}refresh();
}}
pub(super) fn closed(hwnd:HWND){if GROUPS.try_with(|_|()).is_ok(){take(hwnd);}}
thread_local!{static QUIT:Cell<bool>=const{Cell::new(false)};}
/// Close every document of a window. Stops at the first one the user wants to keep.
pub(super) unsafe fn close_frame(f:HWND)->bool{unsafe{
    let mut list=frame::docs(f);if let Some(h)=current(){list.sort_by_key(|v|*v!=h);}
    for h in &list{if (*state(*h)).dirty{activate(*h);}if !can_leave(*h,state(*h)){return false;}(*state(*h)).dirty=false;}
    QUIT.with(|q|q.set(true));for h in list{destroy(h);}QUIT.with(|q|q.set(false));true
}}
/// Whether a tab still holds the untouched blank document it started with.
unsafe fn pristine(s:&State)->bool{!s.dirty&&s.path.is_none()&&s.chars==0&&!s.encrypted&&!s.apart()}
pub(super) unsafe fn find_open(path:&Path)->Option<HWND>{unsafe{all().into_iter().find(|h|{let p=state(*h);!p.is_null()&&(*p).path.as_ref().is_some_and(|q|same_path(q,path))})}}
/// Run `load` in an unused tab: this one if it is untouched, otherwise a new one.
pub(super) unsafe fn in_tab(hwnd:HWND,fresh:bool,load:impl FnOnce(&mut State)->io::Result<()>)->io::Result<HWND>{unsafe{
    let p=state(hwnd);let reuse=!fresh&&pristine(&*p);let target=if reuse{hwnd}else{let h=create_in(GetParent(hwnd),(*p).owner,(*p).dark,None);if h.is_null(){return Err(io::Error::other("Could not open another tab."));}join(h,hwnd,None);let q=state(h);if (*p).deck.is_none()&&!(*p).apart(){(*q).zoom=(*p).zoom;(*q).ruler=(*p).ruler;(*q).view.across=(*p).view.across;}h};
    let q=state(target);
    if let Err(e)=load(&mut *q){if !reuse{(*q).dirty=false;DestroyWindow(target);refresh();}return Err(e);}
    (*q).gallery=false;(*q).file_menu.open=false;if !(*q).apart(){(*q).pages.clear();}(*p).gallery=false;(*p).file_menu.open=false;layout(hwnd,&mut *p);if frame::on(hwnd){activate(target);}else{layout(target,&mut *q);}refresh();std::result::Result::Ok(target)
}}
pub(super) unsafe fn open(hwnd:HWND,path:&Path)->io::Result<HWND>{unsafe{
    if let Some(h)=find_open(path){let p=state(hwnd);(*p).gallery=false;(*p).file_menu.open=false;layout(hwnd,&mut *p);activate(h);return std::result::Result::Ok(h);}
    let h=in_tab(hwnd,false,|s|open_input(s,path))?;record((*state(h)).owner,path);std::result::Result::Ok(h)
}}
pub(super) unsafe fn step(hwnd:HWND,by:i32){unsafe{let g=group(hwnd);let i=g.iter().position(|h|*h==hwnd).unwrap_or(0) as i32;if frame::home().is_some()&&!(0..g.len() as i32).contains(&(i+by)){to_start(hwnd);return;}activate(g[(i+by).rem_euclid(g.len() as i32) as usize]);}}
pub(super) unsafe fn menu(hwnd:HWND,i:usize){unsafe{
    let g=group(hwnd);let Some(tab)=g.get(i).copied() else{return};let Some(n)=popup(hwnd,&["New tab","Move to a new window","Bring all windows together",if frame::split(GetParent(hwnd)){"End side by side"}else{"Show side by side"},"Close other tabs","Close tab"]) else{return};
    match n{0=>command(hwnd,state(hwnd),Cmd::New),1=>{if !detach(tab,None){(*state(hwnd)).status="This document already has its own window.".into();InvalidateRect(hwnd,null(),0);}},2=>merge_all(hwnd),3=>{activate(tab);if let Err(e)=side_by_side(tab){(*state(tab)).status=e.to_string();InvalidateRect(tab,null(),0);}},
        4=>{activate(tab);for h in g{if h!=tab&&!close(h){break;}}activate(tab);},_=>{close(tab);}}
}}
pub(super) unsafe fn close(tab:HWND)->bool{unsafe{let p=state(tab);if (*p).dirty{activate(tab);}if !can_leave(tab,p){return false;}(*p).dirty=false;destroy(tab);true}}

// ---- dragging
#[derive(Clone,Copy)]pub(super) struct Drag{x:i32,y:i32,tab:HWND,moving:bool}
/// Width of one tab. `first` is where they start, `tail` what the window buttons need.
fn slots(n:usize,w:i32,first:i32,tail:i32)->i32{((w-first-36-tail)/n.max(1) as i32).clamp(64,208)}
unsafe fn room(hwnd:HWND)->(i32,i32){unsafe{let (a,b)=frame::ends(hwnd);(if a{FIRST}else{8},if b{150}else{8})}}
pub(super) unsafe fn press(hwnd:HWND,s:&mut State,x:i32,y:i32,w:i32)->bool{unsafe{
    let g=group(hwnd);let (first,tail)=room(hwnd);let bw=slots(g.len(),w,first,tail);if y>=STRIP||x<first{return false;}let i=((x-first)/bw) as usize;if i>=g.len()||(x-first)%bw>bw-26{return false;}
    s.tab_drag=Some(Drag{x,y,tab:g[i],moving:false});SetCapture(hwnd);true
}}
pub(super) unsafe fn dragging(hwnd:HWND,s:&mut State,x:i32,y:i32,w:i32){unsafe{
    let Some(mut d)=s.tab_drag else{return};if !d.moving&&(x-d.x).abs()<6&&(y-d.y).abs()<6{return;}d.moving=true;s.tab_drag=Some(d);let g=group(hwnd);
    let f=GetParent(hwnd);let several=frame::docs(f).len()>1;if !several||!(-14..STRIP+16).contains(&y)||frame::split(f)&&!(-20..w+20).contains(&x){
        s.tab_drag=None;ReleaseCapture();let mut p:POINT=std::mem::zeroed();GetCursorPos(&mut p);let dpi=GetDpiForWindow(hwnd).max(96) as i32;
        if several{let mut r:RECT=std::mem::zeroed();GetWindowRect(f,&mut r);if IsZoomed(f)!=0{r.right=r.left+(r.right-r.left)*3/4;r.bottom=r.top+(r.bottom-r.top)*3/4;}let (l,t)=(p.x-(FIRST+60)*dpi/96,p.y-18*dpi/96);detach(d.tab,Some(RECT{left:l,top:t,right:l+r.right-r.left,bottom:t+r.bottom-r.top}));}
        // The system moves the window from here on.
        PostMessageW(GetParent(d.tab),WM_SYSCOMMAND,0xF012,0);return;
    }
    let (first,tail)=room(hwnd);
    let to=((x-first)/slots(g.len(),w,first,tail)).clamp(0,g.len() as i32-1) as usize;if g[to]!=d.tab{GROUPS.with(|q|{let mut q=q.borrow_mut();if let Some(t)=q.iter_mut().find(|t|t.contains(&hwnd)){t.retain(|h|*h!=d.tab);t.insert(to,d.tab);}});refresh();}
}}
pub(super) unsafe fn drop(hwnd:HWND,s:&mut State)->bool{unsafe{let Some(d)=s.tab_drag.take() else{return false};ReleaseCapture();if !d.moving{activate(d.tab);}else{InvalidateRect(hwnd,null(),0);}true}}
/// After a window was moved: joining happens when it was let go over another tab row.
pub(super) unsafe fn moved(hwnd:HWND){unsafe{let mut p:POINT=std::mem::zeroed();GetCursorPos(&mut p);dropped(hwnd,p);}}
unsafe fn dropped(f:HWND,p:POINT){unsafe{
    let Some(hwnd)=frame::docs(f).into_iter().find(|h|frame::on(*h)) else{return};
    for h in all(){let to=GetParent(h);if to==f||!frame::on(h)||IsWindowVisible(to)==0||IsIconic(to)!=0||frame::home_in(to).is_some(){continue;}let mut r:RECT=std::mem::zeroed();GetWindowRect(h,&mut r);let dpi=GetDpiForWindow(h).max(96) as i32;
        let (first,tail)=room(h);if p.x>=r.left&&p.x<r.right-tail*dpi/96&&p.y>=r.top&&p.y<r.top+STRIP*dpi/96{let n=group(h).len();let at=(((p.x-r.left)*96/dpi-first)/slots(n,(r.right-r.left)*96/dpi,first,tail)).clamp(0,n as i32) as usize;merge(hwnd,h,Some(at));return;}}
}}

/// What can be clicked in the row of tabs, which the start screen shows as well.
#[derive(Clone,Copy,PartialEq,Eq,Debug)]pub(in crate::ui) enum Part{Home,Tab(usize),Close(usize),New,Min,Max,Quit}
/// Draw the row. `here` is the document shown, or none on the start screen, whose top has the colour `paper`.
#[allow(clippy::too_many_arguments)]pub(super) unsafe fn row(c:&Canvas,g:&[HWND],here:Option<HWND>,hover:Option<Part>,w:i32,t:&Theme,paper:u32,zoomed:bool)->Vec<(RECT,Part)>{unsafe{
    let mut hits=vec![];c.box_fill(0,0,w,STRIP,t.chrome,0);let front=|x:i32,bw:i32|{c.box_fill(x,6,bw,STRIP,paper,7);c.box_fill(x,24,bw,STRIP-24,paper,0);};
    let (left,right)=here.map_or((true,true),|h|frame::ends(h));let (first,tail)=here.map_or((FIRST,150),|h|room(h));let away=here.is_some_and(|h|frame::other(h).is_some()&&current()!=Some(h));
    if left{let on=here.is_none();if on{front(8,86);}else if hover==Some(Part::Home){c.box_fill(10,7,82,28,t.hover_chrome,6);}
    let k=if on{t.ink}else{t.muted};c.icon(15,6,22,31,0xE80F,13,k);c.label(41,6,48,31,"Home",12,k,false,false);hits.push((c.rect(8,4,86,STRIP-4),Part::Home));}
    let bw=slots(g.len(),w,first,tail);let mut x=first;
    for (i,h) in g.iter().enumerate(){
        let own=Some(*h)==here;let hot=matches!(hover,Some(Part::Tab(k)|Part::Close(k)) if k==i);
        if own{front(x,bw);}else if hot{c.box_fill(x+2,7,bw-4,28,t.hover_chrome,6);}
        else if i+1<g.len()&&Some(g[i+1])!=here{c.box_fill(x+bw-1,13,1,16,t.line,0);}
        let dirty=(*state(*h)).dirty;let sign=if bw>=110{c.logo(x+9,13,17,Some(kind_of(*h)));22}else{0};c.label(x+12+sign,6,bw-42-sign,31,&title(*h),12,if own&&!away{t.ink}else{t.muted},false,false);hits.push((c.rect(x,4,bw-26,STRIP-4),Part::Tab(i)));
        let cx=x+bw-27;let over=hover==Some(Part::Close(i));if over{c.box_fill(cx,11,20,20,blend(t.ribbon,t.ink,12),4);}
        if dirty&&!over{c.circle(cx+7,18,6,if own{t.ink}else{t.muted});}else if own||hot{c.icon(cx,11,20,20,0xE711,9,t.muted);}hits.push((c.rect(cx+1,11,20,20),Part::Close(i)));x+=bw;
    }
    if hover==Some(Part::New){c.box_fill(x+6,7,28,27,t.hover_chrome,5);}c.icon(x+6,7,28,27,0xE710,12,t.ink);hits.push((c.rect(x+6,7,28,27),Part::New));
    for (i,(part,code)) in [(Part::Min,0xE921),(Part::Max,if zoomed{0xE923}else{0xE922}),(Part::Quit,0xE8BB)].into_iter().enumerate(){if !right{break;}let bx=w-138+i as i32*46;let hot=hover==Some(part);if hot{c.box_fill(bx,0,46,32,if part==Part::Quit{0xc42b1c}else{t.hover_chrome},0);}c.icon(bx,0,46,32,code,10,if hot&&part==Part::Quit{WHITE}else{t.ink});hits.push((c.rect(bx,0,46,32),part));}hits
}}
pub(super) unsafe fn draw(c:&Canvas,s:&mut State,w:i32,t:&Theme){unsafe{
    let hwnd=GetParent(s.host);let cmd=|p|match p{Part::Home=>Cmd::Home,Part::Tab(i)=>Cmd::TabPick(i),Part::Close(i)=>Cmd::TabClose(i),Part::New=>Cmd::TabNew,Part::Min=>Cmd::Min,Part::Max=>Cmd::Max,Part::Quit=>Cmd::Close};
    let hover=match s.hover{Some(Cmd::Home)=>Some(Part::Home),Some(Cmd::TabPick(i))=>Some(Part::Tab(i)),Some(Cmd::TabClose(i))=>Some(Part::Close(i)),Some(Cmd::TabNew)=>Some(Part::New),Some(Cmd::Min)=>Some(Part::Min),Some(Cmd::Max)=>Some(Part::Max),Some(Cmd::Close)=>Some(Part::Quit),_=>None};
    for (r,p) in row(c,&group(hwnd),Some(hwnd),hover,w,t,t.ribbon,IsZoomed(frame::root(hwnd))!=0){s.hits.push((r,cmd(p)));}
}}
#[cfg(test)]mod tests{use super::*;
#[test]fn tabs_open_switch_detach_merge_close(){unsafe{
    let dir=std::env::temp_dir().join(format!("office-tabs-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();let files:Vec<PathBuf>=["a","b","c"].iter().map(|n|{let p=dir.join(format!("{n}.docx"));fs::write(&p,docx::encode_docx(&Document::from_text(n)).unwrap()).unwrap();p}).collect();
    let first=create(null_mut(),false,None,false);let text=|h:HWND|extract((*state(h)).edit).unwrap().plain();
    let a=open(first,&files[0]).unwrap();assert_eq!(a,first,"an untouched blank document is reused");let b=open(a,&files[1]).unwrap();let c=open(b,&files[2]).unwrap();
    assert_eq!(group(a),[a,b,c]);assert_eq!([text(a),text(b),text(c)],["a","b","c"]);assert_eq!(open(a,&files[1]).unwrap(),b,"an open file is not opened twice");assert_eq!(all().len(),3);
    assert_eq!(title(b),"b.docx");
    assert!(detach(b,None));assert_eq!(group(a),[a,c]);assert_eq!(group(b),[b]);assert!(!detach(b,None));merge(b,a,Some(0));assert_eq!(group(c),[b,a,c]);
    activate(c);let shown=|v:&[HWND]|v.iter().filter(|h|IsWindowVisible(**h)!=0).count();assert_eq!(shown(&[a,b,c]),1);assert!(IsWindowVisible(c)!=0);step(c,1);assert!(IsWindowVisible(b)!=0);step(b,-1);assert!(IsWindowVisible(c)!=0);assert_eq!(shown(&[a,b,c]),1);
    // Edits stay with their own tab, and closing the visible tab shows its neighbour.
    select_range((*state(a)).edit,1,1);send((*state(a)).edit,0xc2,1,wide("!").as_ptr() as isize);assert!((*state(a)).dirty&&!(*state(c)).dirty);assert!(close(c));assert_eq!(group(a),[b,a]);assert_eq!(shown(&[a,b]),1);assert_eq!(text(a),"a!");
    let n=in_tab(a,true,|s|{blank(s);std::result::Result::Ok(())}).unwrap();assert_eq!(group(a),[b,a,n]);assert!(in_tab(a,true,|_|Err(io::Error::other("no"))).is_err());assert_eq!(all().len(),3,"a failed open leaves no tab behind");
    detach(n,None);assert_ne!(GetParent(n),GetParent(a));split(n,a);let f=GetParent(n);assert_eq!(GetParent(a),f,"both documents share one window");assert_eq!(shown(&[a,b,n]),3);
    let place=|h:HWND|{let mut r:RECT=std::mem::zeroed();GetWindowRect(h,&mut r);r};let (l,r,whole)=(place(n),place(a),place(f));assert!(l.left==whole.left&&l.right<r.left&&r.right==whole.right&&l.bottom==whole.bottom&&(l.right-l.left-r.right+r.left).abs()<3,"two equal sides");assert_eq!((frame::ends(n),frame::ends(a)),((true,false),(false,true)));
    // Scrolling together moves both, and the button puts everything back in one row.
    for h in [n,a]{let s=&mut *state(h);load_document(s.edit,&Document::from_text(&"line\n".repeat(300))).unwrap();s.pages.clear();ensure_pages(s);layout(h,s);}frame::set_together(f,true);pages::scroll_to(n,&mut *state(n),400);assert_eq!((*state(a)).view.scroll,400);side_by_side(n).unwrap();assert_eq!(group(n).len(),2);assert!(!frame::split(f));let r=place(n);assert_eq!((r.left,r.right),(whole.left,whole.right));
    (*state(n)).dirty=false;load_document((*state(a)).edit,&Document::from_text("a!")).unwrap();merge_all(n);assert_eq!(group(n).len(),3);assert_eq!(shown(&[a,b,n]),1);
    // Dragging along the row reorders, dragging out splits off, dropping on another row joins.
    let order=group(n);let s=&mut *state(n);let w=1200;let bw=slots(3,w,FIRST,150);assert!(press(n,s,FIRST+10,20,w));dragging(n,s,FIRST+bw*2+10,22,w);assert!(drop(n,s));assert_eq!(group(n),[order[1],order[2],order[0]]);
    let s=&mut *state(n);assert!(press(n,s,FIRST+10,20,w));dragging(n,s,FIRST+30,140,w);assert_eq!(group(n).len(),2);let out=order[1];assert_eq!(group(out),[out]);let mut m:MSG=std::mem::zeroed();while PeekMessageW(&mut m,null_mut(),WM_SYSCOMMAND,WM_SYSCOMMAND,PM_REMOVE)!=0{}
    let rest=if out==n{group(order[0])[0]}else{n};let seen=group(rest).into_iter().find(|h|IsWindowVisible(*h)!=0).unwrap();let mut r:RECT=std::mem::zeroed();GetWindowRect(seen,&mut r);dropped(GetParent(out),POINT{x:r.left+300,y:r.top+300});assert_eq!(group(out),[out],"letting go elsewhere changes nothing");dropped(GetParent(out),POINT{x:r.left+60,y:r.top+15});assert_eq!(group(out).len(),3);assert_eq!(group(out)[0],out);assert_eq!(shown(&[a,b,n]),1);
    (*state(a)).dirty=false;let f=GetParent(n);SendMessageW(f,WM_CLOSE,0,0);assert!(all().is_empty()&&IsWindow(f)==0);fs::remove_dir_all(dir).unwrap();
}}
}

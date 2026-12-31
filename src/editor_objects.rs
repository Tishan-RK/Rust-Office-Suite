//! Working with shapes, charts, pictures and diagrams on the page: selecting,
//! dragging handles, typing into shapes, and the commands of their ribbon tabs.
//! An object is selected when its character in the text is, so cut, copy, delete and
//! undo stay those of the text control.
use super::*;
use std::{cell::RefCell,collections::HashMap,rc::Rc,sync::Arc};
use crate::{box_text::{BULLET,HANG,entry},objects::{self,*},shapes,charts::{self,Chart,Series}};use super::wide;
use forms::Field;

#[derive(Clone,Copy,PartialEq,Eq,Debug)]pub(super) enum Ob{Words,TextPlace,Change,Fill,Line,Shadow,Looks,Turn,Wrap,Where,Order,Size,Alt,Delete,Crop,Tune,Swap,Reset,Export,Data,Kind,Colors,Style,Legend,Parts,Flip,Items,Layout,Group,Ungroup,LineUp}
#[derive(Clone)]pub(super) struct Pick{pub cp:i32,pub object:Arc<Object>}
#[derive(Clone)]pub(super) struct Float{pub cp:i32,para:i32,nth:usize,pub object:Arc<Object>}
#[derive(Clone,Copy,PartialEq,Debug)]enum Grip{Size(usize),Turn,Adjust(usize),Move}
/// A drag in progress. `at` is the box on its sheet in twips.
struct Grab{grip:Grip,sheet:usize,start:(f32,f32),at:(f32,f32),before:Object,now:Object,to:(f32,f32),cp:Option<i32>,moved:bool}
#[derive(Default)]pub(super) struct Things{pub pick:Option<Pick>,/// Further objects chosen with Shift or Ctrl.
    pub more:Vec<i32>,/// Points of a line drawn by hand.
    trace:Option<Vec<(f32,f32)>>,/// Lines that a dragged object keeps to: upright or not, and where.
    guides:Vec<(bool,f32)>,pub table:bool,seen:Option<(i32,i32,i32,u32)>,pub version:u32,grab:Option<Grab>,pub draw:Option<Shape>,pub crop:bool,text:Typing,pub back:Option<usize>,press:(u32,i32,i32),hidden:bool}
struct Typing{edit:HWND,cp:i32,/// The box as it is while its words are edited, without them.
    live:Option<Arc<Object>>,start:Text,/// A menu is open and has the keyboard for a moment.
    hold:bool,spot:RECT}
impl Default for Typing{fn default()->Self{Self{edit:null_mut(),cp:0,live:None,start:Text::default(),hold:false,spot:RECT{left:0,top:0,right:0,bottom:0}}}}
#[derive(Default,Clone)]struct Known{floats:Rc<Vec<Float>>,count:usize,stale:bool,/// The list belongs to the cells of a workbook, not to a text.
    fixed:bool}
thread_local!{static FLOATS:RefCell<HashMap<usize,Known>>=RefCell::new(HashMap::new());static SPRITES:RefCell<HashMap<(usize,u32),(Arc<Object>,Pixels,Vec<u8>)>>=RefCell::new(HashMap::new());static COPIED:RefCell<Option<(u32,Vec<u8>)>>=const{RefCell::new(None)};}

// ---- which objects there are
pub(super) unsafe fn scan(edit:HWND)->Rc<Vec<Float>>{unsafe{
    let mut k=Known::default();if let Some(c)=crate::text_control::core(edit){let raw=&c.s.units;let at:Vec<usize>=raw.iter().enumerate().filter(|v|*v.1==65532).map(|v|v.0).collect();k.count=at.len();
        let mut v:Vec<Float>=at.into_iter().enumerate().filter_map(|(nth,cp)|{let object=c.s.look(cp).image.as_ref()?.object.clone().filter(|o|o.floats())?;Some(Float{cp:cp as i32,para:start(raw,cp),nth,object})}).collect();v.sort_by_key(|f|(f.object.place.wrap,f.object.place.z));k.floats=Rc::new(v);}
    let r=k.floats.clone();FLOATS.with(|f|f.borrow_mut().insert(edit as usize,k));r
}}
fn start(raw:&[u16],cp:usize)->i32{raw[..cp.min(raw.len())].iter().rposition(|u|matches!(*u,13|7|12)).map_or(0,|i|i as i32+1)}
pub(super) fn stale(edit:HWND){FLOATS.with(|f|if let Some(k)=f.borrow_mut().get_mut(&(edit as usize)){k.stale=!k.fixed;});}
/// The objects over the cells of a workbook, from the back to the front.
pub(super) fn publish(edit:HWND,list:Vec<(i32,Arc<Object>)>){let v:Vec<Float>=list.into_iter().enumerate().map(|(nth,(cp,object))|Float{cp,para:0,nth,object}).collect();FLOATS.with(|f|f.borrow_mut().insert(edit as usize,Known{count:v.len(),floats:Rc::new(v),stale:false,fixed:true}));}
/// The object at a point of the window.
pub(super) unsafe fn object_at(hwnd:HWND,s:&State,x:i32,y:i32)->Option<i32>{unsafe{under(hwnd,s,x,y).map(|v|v.0)}}
/// Window that shows the objects.
fn canvas(s:&State)->HWND{s.book.as_ref().map_or(s.edit,|d|d.grid)}
pub(super) fn forget(edit:HWND){FLOATS.with(|f|{f.borrow_mut().remove(&(edit as usize));});}
pub(super) unsafe fn floats(edit:HWND)->Rc<Vec<Float>>{unsafe{let k=FLOATS.with(|f|f.borrow().get(&(edit as usize)).filter(|k|!k.stale).map(|k|k.floats.clone()));k.unwrap_or_else(||scan(edit))}}
/// Text was edited: positions move along, and a changed number of objects means a new look.
pub(super) unsafe fn typed(s:&mut State){unsafe{
    s.things.version=s.things.version.wrapping_add(1);let Some(k)=FLOATS.with(|f|f.borrow().get(&(s.edit as usize)).cloned()).filter(|k|!k.fixed) else{return};let Some(raw)=raw_units(s.edit).ok() else{return};let at:Vec<usize>=raw.iter().enumerate().filter(|v|*v.1==65532).map(|v|v.0).collect();
    if at.len()!=k.count||k.stale{stale(s.edit);return;}if k.floats.is_empty(){return;}
    let v:Vec<Float>=k.floats.iter().map(|f|{let cp=at[f.nth];Float{cp:cp as i32,para:start(&raw,cp),..f.clone()}}).collect();FLOATS.with(|f|if let Some(k)=f.borrow_mut().get_mut(&(s.edit as usize)){k.floats=Rc::new(v);});
}}
unsafe fn selected(edit:HWND)->Option<docx::Image>{unsafe{let c=crate::text_control::core(edit)?;let (a,b)=c.range();(a..b).find(|i|c.s.units[*i]==65532).and_then(|i|c.s.look(i).image.clone())}}
/// Follow the selection: which object is selected, and whether the cursor is in a table.
pub(super) unsafe fn refresh(hwnd:HWND,s:&mut State){unsafe{
    if s.edit.is_null()||s.loading||s.apart()||!s.things.text.edit.is_null(){return;}let r=selection(s.edit);let key=(r.min,r.max,pages::text_length(s.edit),s.things.version);if s.things.seen==Some(key){return;}s.things.seen=Some(key);s.things.more.clear();
    let had=s.things.pick.as_ref().map(|p|p.cp);let image=if r.max==r.min+1&&raw_units(s.edit).is_ok_and(|v|v.get(r.min as usize)==Some(&65532)){selected(s.edit)}else{None};
    s.things.pick=image.map(|i|Pick{cp:r.min,object:i.object.clone().unwrap_or_else(||Arc::new(picture_object(&i)))});
    let mut p=pf();send(s.edit,EM_GETPARAFORMAT,0,&mut p as *mut _ as isize);s.things.table=p.reserved&0x4000!=0;
    let now=s.things.pick.as_ref().map(|p|p.cp);if now!=had{s.things.crop=false;}let deck=s.deck.is_some();let hide=now.is_some()||deck;if hide!=s.things.hidden{s.things.hidden=hide;send(s.edit,WM_USER+63,hide as usize,0);}
    // The tab for the selected object opens by itself and leaves with it.
    if now.is_some()&&s.tab!=7&&!deck{s.things.back=Some(s.tab);s.tab=7;}else if now.is_none()&&(s.tab==7||s.tab==8&&!s.things.table){s.tab=s.things.back.take().filter(|t|*t<7||*t==9||deck).unwrap_or(0);}
    InvalidateRect(hwnd,null(),0);InvalidateRect(s.edit,null(),0);
}}

// ---- where they are
fn placed(p:PageSetup,o:&Object,para:f32)->(f32,f32){
    let q=&o.place;let axis=|rel:u8,al:u8,off:i32,size:i32,page:i32,a:i32,b:i32,own:f32|{let (from,to)=match rel{0=>(0.0,page as f32),1=>(a as f32,(page-b) as f32),_=>(own,own)};match al{1=>from,2=>(from+to-size as f32)/2.0,3=>to-size as f32,_=>from+off as f32}};
    (axis(q.hrel,q.halign,q.x,o.w,p.width,p.left,p.right,p.left as f32),axis(q.vrel,q.valign,q.y,o.h,p.height,p.top,p.bottom,para))
}
/// Box of an object in twips on its sheet, with the place of that sheet in the window.
struct Seen{sheet:usize,left:f32,top:f32,k:f32,x:f32,y:f32}
impl Seen{fn px(&self,x:f32,y:f32)->(f32,f32){(self.left+(self.x+x)*self.k,self.top+(self.y+y)*self.k)}}
unsafe fn seen(hwnd:HWND,s:&State,cp:i32,o:&Object)->Option<Seen>{unsafe{
    let (sheet,x,y)=pages::object_place(s,cp)?;let (left,top,k)=pages::sheet_place(hwnd,s,sheet)?;let _=o;Some(Seen{sheet,left,top,k,x,y})
}}
/// Whether several objects are dragged together.
fn moving(s:&State)->bool{!s.things.more.is_empty()&&s.things.grab.as_ref().is_some_and(|g|g.moved&&g.grip==Grip::Move&&g.cp.is_some())}
/// Objects that the page leaves out because they are shown as they are being changed.
pub(super) fn elsewhere(s:&State)->Vec<usize>{let mut v=vec![];if let Some(cp)=s.things.grab.as_ref().filter(|g|g.moved).and_then(|g|g.cp){v.push(cp as usize);if moving(s){v.extend(s.things.more.iter().map(|c|*c as usize));}}if !s.things.text.edit.is_null()&&s.things.text.live.is_some(){v.push(s.things.text.cp as usize);}v}

// ---- drawing
/// Paint pixels with their transparency; `behind` lets text already there show through.
pub(super) unsafe fn blit(dc:HDC,x:i32,y:i32,p:&Pixels,behind:bool){unsafe{
    let mem=CreateCompatibleDC(dc);let mut bits:*mut c_void=null_mut();let bmp=CreateDIBSection(mem,&bitmap_info(p.w,p.h),DIB_RGB_COLORS,&mut bits,null_mut(),0);if bmp.is_null()||bits.is_null(){DeleteDC(mem);return;}
    let to=std::slice::from_raw_parts_mut(bits as *mut u8,p.data.len());to.copy_from_slice(&p.data);if behind{for q in to.chunks_exact_mut(4){let rest=255-q[3];for v in &mut q[..3]{*v=v.saturating_add(rest);}}}
    let old=SelectObject(mem,bmp);if behind{BitBlt(dc,x,y,p.w,p.h,mem,0,0,SRCAND);}else{GdiAlphaBlend(dc,x,y,p.w,p.h,mem,0,0,p.w,p.h,BLENDFUNCTION{BlendOp:0,BlendFlags:0,SourceConstantAlpha:255,AlphaFormat:1});}SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);
}}
unsafe fn sprite(dc:HDC,o:&Arc<Object>,x:f32,y:f32,k:f32,behind:bool){unsafe{
    let b=objects::bounds(o);let (x,y)=((x+b.0*k).round() as i32,(y+b.1*k).round() as i32);
    SPRITES.with(|c|{let mut c=c.borrow_mut();if c.len()>80{c.clear();}let e=match c.entry((Arc::as_ptr(o) as usize,k.to_bits())){std::collections::hash_map::Entry::Occupied(e)=>e.into_mut(),std::collections::hash_map::Entry::Vacant(e)=>{let Some(mut p)=objects::pixels(o,k).ok() else{return};p.data=p.premultiplied();e.insert((o.clone(),p,vec![]))}};blit(dc,x,y,&e.1,behind);});
}}
fn grips(o:&Object,k:f32,crop:bool)->Vec<(Grip,(f32,f32))>{
    let (w,h)=(o.w as f32,o.h as f32);let mut v=vec![];if o.shape().is_some_and(|s|shapes::connector(&s.preset)){v=vec![(Grip::Size(0),(0.0,0.0)),(Grip::Size(4),(w,h))];}else{
        for (i,(x,y)) in CORNERS.iter().enumerate(){if (i%2==1)&&(if *x==0.5{w}else{h})*k<30.0{continue;}v.push((Grip::Size(i),(w*x,h*y)));}
        if matches!(o.kind,Kind::Grid(_)){v.clear();}else if o.equation().is_some(){v.retain(|v|matches!(v.0,Grip::Size(i) if i%2==0));}else if !crop&&o.chart().is_none(){v.push((Grip::Turn,(w/2.0,-24.0/k*if o.fv{-1.0}else{1.0}+if o.fv{h}else{0.0})));}}
    if !crop&&let Some(s)=o.shape()&&s.free.is_none(){v.extend(shapes::handles(&s.preset,w,h,&s.adj).into_iter().map(|(i,p)|(Grip::Adjust(i),p)));}
    v.into_iter().map(|(g,(x,y))|(g,objects::turn(o,x,y))).collect()
}
/// Handles clockwise from the top left.
const CORNERS:[(f32,f32);8]=[(0.0,0.0),(0.5,0.0),(1.0,0.0),(1.0,0.5),(1.0,1.0),(0.5,1.0),(0.0,1.0),(0.0,0.5)];
/// The box that is being written into, as it looks at the moment.
fn live(s:&State,cp:i32)->Option<&Arc<Object>>{let t=&s.things.text;t.live.as_ref().filter(|_|!t.edit.is_null()&&t.cp==cp)}
/// Everything drawn over the text, in window coordinates less `(dx,dy)`.
pub(super) unsafe fn overlay(dc:HDC,hwnd:HWND,s:&State,dx:i32,dy:i32){unsafe{
    if !pages::live(s)||s.pages.is_empty(){return;}let dragged=s.things.grab.as_ref().filter(|g|g.moved).and_then(|g|g.cp);let (dx,dy)=(dx as f32,dy as f32);let mut area:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut area);
    for f in floats(s.edit).iter(){if dragged==Some(f.cp){continue;}let Some(object)=live(s,f.cp) else{continue};let Some(q)=seen(hwnd,s,f.cp,object) else{continue};let b=objects::bounds(object);let (x,y)=q.px(0.0,0.0);if y+b.3*q.k<0.0||y+b.1*q.k>area.bottom as f32{continue;}sprite(dc,object,x-dx,y-dy,q.k,f.object.place.wrap==BEHIND);}
    if !s.things.more.is_empty()&&!moving(s){let mut g=null_mut();if GdipCreateFromHDC(dc,&mut g)==0{GdipSetSmoothingMode(g,SmoothingModeAntiAlias8x8);{let u=GetDpiForWindow(hwnd).max(96) as f32/96.0;let line=objects::pen(0xff2b6cd4,1.5*u);for f in floats(s.edit).iter().filter(|f|s.things.more.contains(&f.cp)){if let Some(q)=seen(hwnd,s,f.cp,&f.object){let c=[0,2,4,6].map(|i:usize|{let t=objects::turn(&f.object,f.object.w as f32*CORNERS[i].0,f.object.h as f32*CORNERS[i].1);let (x,y)=q.px(t.0,t.1);(x-dx,y-dy)});for i in 0..4{GdipDrawLine(g,line.0,c[i].0,c[i].1,c[(i+1)%4].0,c[(i+1)%4].1);}}}}GdipDeleteGraphics(g);}}
    let (o,q)=if let Some(g)=s.things.grab.as_ref().filter(|g|g.moved){let Some((left,top,k))=pages::sheet_place(hwnd,s,g.sheet) else{return};let q=Seen{sheet:g.sheet,left,top,k,x:g.to.0,y:g.to.1};let (x,y)=q.px(0.0,0.0);if moving(s){let by=((g.to.0-g.at.0)*k,(g.to.1-g.at.1)*k);for f in floats(s.edit).iter().filter(|f|s.things.more.contains(&f.cp)){if let Some(q)=seen(hwnd,s,f.cp,&f.object){let (x,y)=q.px(0.0,0.0);sprite(dc,&f.object,x-dx+by.0,y-dy+by.1,k,false);}}}let o=Arc::new(g.now.clone());sprite(dc,&o,x-dx,y-dy,k,false);
            let far=if s.book.is_some(){(4.0e6,4.0e6)}else{(s.setup.width as f32,s.setup.height as f32)};let end=|v:f32|v.min(30000.0);for (up,at) in &s.things.guides{let v=at*k;let pen=CreatePen(PS_SOLID,1,rgb(0xe0567a));let old=SelectObject(dc,pen);let (a,b)=if *up{((left+v-dx,top-dy),(left+v-dx,end(top+far.1*k-dy)))}else{((left-dx,top+v-dy),(end(left+far.0*k-dx),top+v-dy))};MoveToEx(dc,a.0.round() as i32,a.1.round() as i32,null_mut());LineTo(dc,b.0.round() as i32,b.1.round() as i32);SelectObject(dc,old);DeleteObject(pen);}
            (o,q)}
        else if let Some(p)=&s.things.pick{let object=live(s,p.cp).unwrap_or(&p.object);let Some(q)=seen(hwnd,s,p.cp,object) else{return};
            // The text control draws small handles of its own; paper and object go over them.
            if !p.object.floats()&&live(s,p.cp).is_some(){let b=objects::bounds(object);let ((l,t),(r,e))=(q.px(b.0,b.1),q.px(b.2,b.3));let w=CreateSolidBrush(rgb(WHITE));FillRect(dc,&RECT{left:(l-dx).round() as i32-1,top:(t-dy).round() as i32-1,right:(r-dx).round() as i32+2,bottom:(e-dy).round() as i32+2},w);DeleteObject(w);let (x,y)=q.px(0.0,0.0);sprite(dc,object,x-dx,y-dy,q.k,false);}
            (object.clone(),q)}else{return};
    let mut g=null_mut();if GdipCreateFromHDC(dc,&mut g)!=0{return;}GdipSetSmoothingMode(g,SmoothingModeAntiAlias8x8);let at=|x:f32,y:f32|{let (x,y)=q.px(x,y);(x-dx,y-dy)};let u=GetDpiForWindow(hwnd).max(96) as f32/96.0;let accent=if s.things.crop{0xff202020}else{0xff2b6cd4};
    let line=objects::pen(accent,u);if !o.shape().is_some_and(|s|shapes::connector(&s.preset)){let c:Vec<_>=[0,2,4,6].iter().map(|i|{let (x,y)=CORNERS[*i];let t=objects::turn(&o,o.w as f32*x,o.h as f32*y);at(t.0,t.1)}).collect();for i in 0..4{GdipDrawLine(g,line.0,c[i].0,c[i].1,c[(i+1)%4].0,c[(i+1)%4].1);}}
    let list=grips(&o,q.k,s.things.crop);if let Some(t)=list.iter().find(|v|v.0==Grip::Turn){let a=objects::turn(&o,o.w as f32/2.0,if o.fv{o.h as f32}else{0.0});let (a,b)=(at(a.0,a.1),at(t.1.0,t.1.1));GdipDrawLine(g,line.0,a.0,a.1,b.0,b.1);}
    for (kind,(x,y)) in list{let (x,y)=at(x,y);let r=if kind==Grip::Turn{5.5}else{4.5}*u;let b=objects::solid(match kind{Grip::Adjust(_)=>0xffffc83d,_ if s.things.crop=>0xff202020,_=>0xffffffff});let p=objects::pen(if matches!(kind,Grip::Adjust(_)){0xff9a6b00}else{accent},1.2*u);GdipFillEllipse(g,b.0,x-r,y-r,2.0*r,2.0*r);GdipDrawEllipse(g,p.0,x-r,y-r,2.0*r,2.0*r);}
    GdipDeleteGraphics(g);
}}
pub(super) unsafe fn repaint(hwnd:HWND,s:&State){unsafe{InvalidateRect(hwnd,null(),0);InvalidateRect(canvas(s),null(),0);}}

// ---- mouse
/// Whether a point inside the unturned box touches the drawing.
unsafe fn touches(o:&Object,x:f32,y:f32,slack:f32)->bool{unsafe{
    let Kind::Shape(s)=&o.kind else{return x>=0.0&&y>=0.0&&x<=o.w as f32&&y<=o.h as f32};if x< -slack||y< -slack||x>o.w as f32+slack||y>o.h as f32+slack{return false;}if (!s.text.text.is_empty()||!o.tag.hint.is_empty())&&x>=0.0&&y>=0.0&&x<=o.w as f32&&y<=o.h as f32{return true;}
    objects::ready();let pen=objects::pen(0xff000000,slack*2.0+s.line.width as f32*5.0);for p in objects::paths(s,o.w as f32,o.h as f32){let d=objects::outline(&p.d,1.0);let mut hit=0;if p.fill&&s.fill.on{GdipIsVisiblePathPoint(d.0,x,y,null_mut(),&mut hit);}if hit==0{GdipIsOutlineVisiblePathPoint(d.0,x,y,pen.0,null_mut(),&mut hit);}if hit!=0{return true;}}false
}}
unsafe fn under(hwnd:HWND,s:&State,x:i32,y:i32)->Option<(i32,Arc<Object>)>{unsafe{
    let (fx,fy)=(x as f32,y as f32);let list=floats(s.edit);let on=|cp:i32,o:&Object|->bool{let Some(q)=seen(hwnd,s,cp,o) else{return false};let (a,b)=objects::unturned(o,(fx-q.left)/q.k-q.x,(fy-q.top)/q.k-q.y);touches(o,a,b,5.0/q.k)};
    for f in list.iter().rev().filter(|f|f.object.place.wrap!=BEHIND){if on(f.cp,&f.object){return Some((f.cp,f.object.clone()));}}
    if s.apart(){return None;}let raw=raw_units(s.edit).ok()?;if raw.contains(&65532){let (_,cp)=pages::hit(hwnd,s,x,y);for c in [cp,cp-1,cp+1]{if c<0||raw.get(c as usize)!=Some(&65532)||list.iter().any(|f|f.cp==c){continue;}
        if s.things.pick.as_ref().is_some_and(|p|p.cp==c&&on(c,&p.object)){return s.things.pick.as_ref().map(|p|(c,p.object.clone()));}
        let old=selection(s.edit);let Some(img)=({let v=s.things.seen;let _=v;send(s.edit,WM_SETREDRAW,0,0);select_range(s.edit,c,c+1);let i=selected(s.edit);select_range(s.edit,old.min,old.max);send(s.edit,WM_SETREDRAW,1,0);i}) else{continue};let o=img.object.clone().unwrap_or_else(||Arc::new(picture_object(&img)));if on(c,&o){return Some((c,o));}}}
    // Behind the text, only where there is no writing.
    for f in list.iter().rev().filter(|f|f.object.place.wrap==BEHIND){if on(f.cp,&f.object){let (_,cp)=pages::hit(hwnd,s,x,y);if let Some(p)=pages::spot(hwnd,s,cp){let near=raw.get(cp as usize).is_some_and(|u|!matches!(*u,13|7))||cp>0&&raw.get(cp as usize-1).is_some_and(|u|!matches!(*u,13|7));if near&&(p.x-fx).abs()<40.0&&fy>=p.y&&fy<p.y+500.0*p.k{return None;}}return Some((f.cp,f.object.clone()));}}None
}}
unsafe fn grip_at(hwnd:HWND,s:&State,x:i32,y:i32)->Option<Grip>{unsafe{let p=s.things.pick.as_ref()?;let q=seen(hwnd,s,p.cp,&p.object)?;let u=GetDpiForWindow(hwnd).max(96) as f32/96.0;grips(&p.object,q.k,s.things.crop).into_iter().rev().map(|(g,(a,b))|{let (a,b)=q.px(a,b);(g,(a-x as f32).powi(2)+(b-y as f32).powi(2))}).filter(|v|v.1<(8.0*u).powi(2)).min_by(|a,b|a.1.total_cmp(&b.1)).map(|v|v.0)}}
pub(super) unsafe fn cursor(hwnd:HWND,s:&State,x:i32,y:i32)->Option<windows_sys::core::PCWSTR>{unsafe{over(hwnd,s,x,y).or(s.deck.is_some().then_some(IDC_ARROW))}}
pub(super) unsafe fn over(hwnd:HWND,s:&State,x:i32,y:i32)->Option<windows_sys::core::PCWSTR>{unsafe{
    if !pages::live(s){return None;}if s.things.draw.is_some(){return Some(IDC_CROSS);}if let Some(g)=grip_at(hwnd,s,x,y){return Some(match g{Grip::Size(i)=>{let turn=s.things.pick.as_ref().map_or(0.0,|p|p.object.rot);match (i as i32+(turn/45.0).round() as i32).rem_euclid(4){0=>IDC_SIZENWSE,1=>IDC_SIZENS,2=>IDC_SIZENESW,_=>IDC_SIZEWE}},Grip::Turn=>IDC_HAND,_=>IDC_ARROW});}
    if floats(s.edit).is_empty()&&s.things.pick.is_none(){return None;}
    if let Some(p)=&s.things.pick&&let Some(q)=seen(hwnd,s,p.cp,&p.object){let (a,b)=objects::unturned(&p.object,(x as f32-q.left)/q.k-q.x,(y as f32-q.top)/q.k-q.y);if touches(&p.object,a,b,5.0/q.k){return Some(if boxy(&p.object)&&inside(hwnd,s,p.cp,&p.object,x,y){IDC_IBEAM}else{IDC_SIZEALL});}}
    floats(s.edit).iter().rev().find(|f|f.object.place.wrap==FRONT&&seen(hwnd,s,f.cp,&f.object).is_some_and(|q|{let (a,b)=objects::unturned(&f.object,(x as f32-q.left)/q.k-q.x,(y as f32-q.top)/q.k-q.y);touches(&f.object,a,b,5.0/q.k)})).map(|f|if boxy(&f.object)&&inside(hwnd,s,f.cp,&f.object,x,y){IDC_IBEAM}else{IDC_SIZEALL})
}}
/// A press at a point of the window. True when an object or a new drawing took it.
pub(super) unsafe fn press(hwnd:HWND,p:*mut State,x:i32,y:i32)->bool{unsafe{
    let s=&mut *p;if !pages::live(s)||s.pages.is_empty(){return false;}end_text(hwnd,s,true);let u=GetDpiForWindow(hwnd).max(96) as i32;let now=GetMessageTime() as u32;let twice=now.wrapping_sub(s.things.press.0)<GetDoubleClickTime()&&(x-s.things.press.1).abs()+(y-s.things.press.2).abs()<8*u/96;s.things.press=(now,x,y);
    if let Some(shape)=s.things.draw.clone(){let Some((sheet,left,top,k))=pages::sheet_under(hwnd,s,x,y) else{return false};let at=((x as f32-left)/k,(y as f32-top)/k);if let Some(t)=&mut s.things.trace{*t=vec![at];}let mut o=Object::new(1,1,Kind::Shape(shape));o.place=Place{wrap:FRONT,z:next_z(s.edit),..Place::default()};s.things.grab=Some(Grab{grip:Grip::Size(4),sheet,start:at,at,before:o.clone(),now:o,to:at,cp:None,moved:false});SetCapture(hwnd);return true;}
    let (grip,cp,o)=if let Some(g)=grip_at(hwnd,s,x,y){let k=s.things.pick.as_ref().unwrap();(g,k.cp,k.object.clone())}else if let Some((cp,o))=under(hwnd,s,x,y){(Grip::Move,cp,o)}else{if s.deck.is_some(){slides::empty_press(hwnd,s,x,y);return true;}return false};
    if matches!(o.kind,Kind::Grid(_)){hf::enter_grid(hwnd,p,cp,Some((x,y)));return true;}
    if (GetKeyState(VK_SHIFT as i32)<0||GetKeyState(VK_CONTROL as i32)<0)&&grip==Grip::Move&&toggle(s,cp,&o){repaint(hwnd,s);return true;}
    if grip==Grip::Move&&s.things.more.contains(&cp){let mut v=vec![cp];v.extend(s.things.pick.as_ref().map(|p|p.cp));v.extend(s.things.more.iter().filter(|c|**c!=cp));slides::choose(hwnd,s,&v);}
    if s.things.pick.as_ref().map(|p|p.cp)!=Some(cp){if s.book.is_some(){sheets::choose(hwnd,s,&[cp]);SetFocus(typing_place(s));}else{s.view.changing+=1;select_range(s.edit,cp,cp+1);s.view.changing-=1;SetFocus(s.edit);pages::sync(hwnd,s,false);refresh(hwnd,s);}}else{SetFocus(typing_place(s));}
    if twice&&grip==Grip::Move{s.things.press.0=0;match &o.kind{Kind::Shape(q) if !shapes::connector(&q.preset)=>open_text(hwnd,s,Some((x,y))),Kind::Chart(_)|Kind::Equation(_)=>command(hwnd,p,Cmd::Obj(Ob::Data)),Kind::Group{layout,..} if !layout.is_empty()=>command(hwnd,p,Cmd::Obj(Ob::Items)),Kind::Picture(_) if o.tag.media.is_some()=>command(hwnd,p,Cmd::Sl(slides::Sl::Clip(1))),Kind::Picture(_)=>{s.things.crop=!s.things.crop;repaint(hwnd,s);},_=>{}}return true;}
    let Some(q)=seen(hwnd,s,cp,&o) else{return true};s.things.grab=Some(Grab{grip,sheet:q.sheet,start:((x as f32-q.left)/q.k,(y as f32-q.top)/q.k),at:(q.x,q.y),before:(*o).clone(),now:(*o).clone(),to:(q.x,q.y),cp:Some(cp),moved:false});SetCapture(hwnd);repaint(hwnd,s);true
}}
/// Add an object to the selection, or take it out again.
fn toggle(s:&mut State,cp:i32,o:&Object)->bool{let Some(p)=&s.things.pick else{return false};if p.cp==cp||!o.floats()||!p.object.floats(){return false;}if let Some(i)=s.things.more.iter().position(|c|*c==cp){s.things.more.remove(i);}else{s.things.more.push(cp);}s.status=if s.things.more.is_empty(){String::new()}else{format!("{} objects selected",s.things.more.len()+1)};true}
/// A smooth outline through the points of a stroke, with its box.
fn stroke(points:&[(f32,f32)],slack:f32)->((f32,f32),i32,i32,Shape){
    fn thin(p:&[(f32,f32)],slack:f32,out:&mut Vec<(f32,f32)>){let (a,b)=(p[0],p[p.len()-1]);let len=(b.0-a.0).hypot(b.1-a.1);let far=p.iter().enumerate().map(|(i,q)|(i,if len<1.0{(q.0-a.0).hypot(q.1-a.1)}else{((b.0-a.0)*(a.1-q.1)-(a.0-q.0)*(b.1-a.1)).abs()/len})).max_by(|x,y|x.1.total_cmp(&y.1)).unwrap();if far.1>slack&&far.0>0&&far.0<p.len()-1{thin(&p[..=far.0],slack,out);thin(&p[far.0..],slack,out);}else{out.push(b);}}
    let mut v=vec![points[0]];if points.len()>1{thin(points,slack,&mut v);}let last=v.len()-1;
    let closed=last>2&&(v[0].0-v[last].0).hypot(v[0].1-v[last].1)<slack*10.0;if closed{v[last]=v[0];}
    let min=v.iter().fold((f32::MAX,f32::MAX),|m,p|(m.0.min(p.0),m.1.min(p.1)));let max=v.iter().fold((f32::MIN,f32::MIN),|m,p|(m.0.max(p.0),m.1.max(p.1)));
    let p:Vec<(f32,f32)>=v.iter().map(|q|((q.0-min.0).round(),(q.1-min.1).round())).collect();let at=|i:i32|if closed{p[i.rem_euclid(last as i32) as usize]}else{p[i.clamp(0,last as i32) as usize]};let mut d=vec![0.0,p[0].0,p[0].1];
    for i in 0..last as i32{let (a,b,c,e)=(at(i-1),p[i as usize],p[i as usize+1],at(i+2));d.extend([2.0,b.0+(c.0-a.0)/6.0,b.1+(c.1-a.1)/6.0,c.0-(e.0-b.0)/6.0,c.1-(e.1-b.1)/6.0,c.0,c.1].map(|v|v.round()));}if closed{d.push(3.0);}
    let (w,h)=((max.0-min.0).round().max(20.0),(max.1-min.1).round().max(20.0));let mut s=Shape::named("freehand");s.free=Some((w,h,vec![d]));if closed{s.fill=Fill::default();s.line.width=4;}(min,w as i32,h as i32,s)
}
/// New size and place of a box when a handle is dragged to a point given in its old, unturned box.
fn resized(o:&Object,i:usize,x:f32,y:f32,keep:bool,centre:bool)->(Object,(f32,f32)){
    let (fx,fy)=CORNERS[i];let (w,h)=(o.w as f32,o.h as f32);let mut n=o.clone();
    if o.shape().is_some_and(|s|shapes::connector(&s.preset)){
        // Ends of a line move freely; the box and its mirroring follow.
        let (mut a,mut b)=(objects::turn(o,0.0,0.0),objects::turn(o,w,h));let p=objects::turn(o,x,y);let p=if keep{let q=if i==0{b}else{a};let (dx,dy)=(p.0-q.0,p.1-q.1);let len=dx.hypot(dy);let t=(dy.atan2(dx)/std::f32::consts::FRAC_PI_4/0.5).round()*0.5*std::f32::consts::FRAC_PI_4;(q.0+len*t.cos(),q.1+len*t.sin())}else{p};if i==0{a=p;}else{b=p;}
        n.rot=0.0;n.fh=b.0<a.0;n.fv=b.1<a.1;n.w=(b.0-a.0).abs().round().clamp(1.0,31680.0) as i32;n.h=(b.1-a.1).abs().round().clamp(1.0,31680.0) as i32;return(n,(a.0.min(b.0),a.1.min(b.1)));
    }
    let least=if matches!(o.kind,Kind::Shape(_)){40.0}else{200.0};let twice=if centre{2.0}else{1.0};
    let mut nw=match fx{1.0=>w+(x-w)*twice,0.0=>w-x*twice,_=>w}.clamp(least,31680.0);let mut nh=match fy{1.0=>h+(y-h)*twice,0.0=>h-y*twice,_=>h}.clamp(least,31680.0);
    if keep&&fx!=0.5&&fy!=0.5{let k=(nw/w).max(nh/h).max(least/w.min(h)).min(31680.0/w.max(h));nw=w*k;nh=h*k;}
    n.w=nw.round() as i32;n.h=nh.round() as i32;let hold=if centre{(0.5,0.5)}else{(1.0-fx,1.0-fy)};let (a,b)=(objects::turn(o,w*hold.0,h*hold.1),objects::turn(&n,n.w as f32*hold.0,n.h as f32*hold.1));(n,(a.0-b.0,a.1-b.1))
}
/// Dragging an edge while cropping hides that part instead of scaling.
fn cropped(o:&Object,i:usize,x:f32,y:f32)->(Object,(f32,f32)){
    let Kind::Picture(p)=&o.kind else{return(o.clone(),(0.0,0.0))};let (fx,fy)=CORNERS[i];let c=p.crop.map(|v|v as f32/100000.0);let (w,h)=(o.w as f32,o.h as f32);let (tw,th)=(w/(1.0-c[0]-c[2]).max(0.01),h/(1.0-c[1]-c[3]).max(0.01));
    let (x,y)=(x.clamp(if fx==0.0{-c[0]*tw}else{200.0},if fx==1.0{w+c[2]*tw}else{w-200.0}),y.clamp(if fy==0.0{-c[1]*th}else{200.0},if fy==1.0{h+c[3]*th}else{h-200.0}));let (mut n,d)=resized(o,i,x,y,false,false);let Kind::Picture(q)=&mut n.kind else{unreachable!()};
    if fx==0.0{q.crop[0]=((c[0]+x/tw)*100000.0).round().clamp(0.0,95000.0) as i32;}if fx==1.0{q.crop[2]=((c[2]+(w-x)/tw)*100000.0).round().clamp(0.0,95000.0) as i32;}if fy==0.0{q.crop[1]=((c[1]+y/th)*100000.0).round().clamp(0.0,95000.0) as i32;}if fy==1.0{q.crop[3]=((c[3]+(h-y)/th)*100000.0).round().clamp(0.0,95000.0) as i32;}(n,d)
}
pub(super) unsafe fn drag(hwnd:HWND,s:&mut State,x:i32,y:i32)->bool{unsafe{
    if s.things.grab.is_none(){return false;}let deck=s.deck.is_some()||s.book.is_some();let paper=if s.book.is_some(){"sheet"}else{"page"};s.things.guides.clear();let shift=GetKeyState(VK_SHIFT as i32)<0;let ctrl=GetKeyState(VK_CONTROL as i32)<0;let crop=s.things.crop;let sheet=pages::sheet_under(hwnd,s,x,y);let g=s.things.grab.as_mut().unwrap();
    if g.grip==Grip::Move&&let Some(v)=sheet{g.sheet=v.0;}let n=g.sheet;let Some((left,top,k))=pages::sheet_place(hwnd,s,n) else{return true};let g=s.things.grab.as_mut().unwrap();let at=((x as f32-left)/k,(y as f32-top)/k);
    if !g.moved{let (a,b)=((at.0-g.start.0)*k,(at.1-g.start.1)*k);if a.hypot(b)<4.0{return true;}g.moved=true;}
    if g.cp.is_none()&&let Some(t)=&mut s.things.trace{if t.len()<20000{t.push(at);}let (to,w,h,shape)=stroke(t,8.0);g.now=Object{w,h,kind:Kind::Shape(Shape{fill:Fill{on:false,..Fill::default()},line:Shape::named("freehand").line,..shape}),..g.before.clone()};g.to=to;repaint(hwnd,s);UpdateWindow(hwnd);UpdateWindow(canvas(s));return true;}
    let o=&g.before;let local=objects::unturned(o,at.0-g.at.0,at.1-g.at.1);
    match g.grip{
        Grip::Move=>{let mut to=(g.at.0+at.0-g.start.0,g.at.1+at.1-g.start.1);if shift{if (to.0-g.at.0).abs()>(to.1-g.at.1).abs(){to.1=g.at.1;}else{to.0=g.at.0;}}g.to=to;if deck&&!ctrl{let (size,cp)=((g.now.w as f32,g.now.h as f32),g.cp);snap(s,size,cp,6.0/k);}}
        Grip::Size(i)=>{let picture=matches!(o.kind,Kind::Picture(_)|Kind::Group{..}|Kind::Equation(_));let (n,d)=if crop{cropped(o,i,local.0,local.1)}else if g.cp.is_none()&&!o.shape().is_some_and(|s|shapes::connector(&s.preset)){let (dx,dy)=(at.0-g.at.0,at.1-g.at.1);let (mut w,mut h)=(dx.abs(),dy.abs());if shift{w=w.max(h);h=w;}let mut n=o.clone();n.w=w.max(20.0) as i32;n.h=h.max(20.0) as i32;(n,(if dx<0.0{-w}else{0.0},if dy<0.0{-h}else{0.0}))}else{resized(o,i,local.0,local.1,picture!=shift,ctrl)};g.now=n;g.to=(g.at.0+d.0,g.at.1+d.1);}
        Grip::Turn=>{let (cx,cy)=(g.at.0+o.w as f32/2.0,g.at.1+o.h as f32/2.0);let mut a=(at.0-cx).atan2(-(at.1-cy)).to_degrees();if shift{a=(a/15.0).round()*15.0;}else{let near=(a/90.0).round()*90.0;if (a-near).abs()<3.0{a=near;}}g.now.rot=a.rem_euclid(360.0).round()%360.0;}
        Grip::Adjust(i)=>{if let Some(q)=g.now.shape_mut(){q.adj=shapes::adjust(&q.preset,o.w as f32,o.h as f32,&q.adj,i,local.0,local.1);}}
    }
    let g=s.things.grab.as_ref().unwrap();s.status=match g.grip{Grip::Turn=>format!("{}\u{b0}",g.now.rot),Grip::Move=>format!("{} from the left, {} from the top of the {paper}",cm(g.to.0),cm(g.to.1)),_=>format!("{} \u{d7} {}",cm(g.now.w as f32),cm(g.now.h as f32))};repaint(hwnd,s);UpdateWindow(hwnd);UpdateWindow(canvas(s));true
}}
/// Keep to the middle of the slide and to the edges and middles of other objects that are near.
unsafe fn snap(s:&mut State,size:(f32,f32),cp:Option<i32>,near:f32){unsafe{
    let page=s.pages.get(s.view.active).copied();let last=s.view.active+1==s.pages.len();let mut lines=if s.book.is_some(){(vec![],vec![])}else{(vec![s.setup.width as f32/2.0],vec![s.setup.height as f32/2.0])};
    if let Some(r)=page{for f in floats(s.edit).iter().filter(|f|f.cp>=r.min&&(last||f.cp<r.max)&&Some(f.cp)!=cp&&!s.things.more.contains(&f.cp)&&f.object.rot==0.0){let (x,y,w,h)=(f.object.place.x as f32,f.object.place.y as f32,f.object.w as f32,f.object.h as f32);lines.0.extend([x,x+w/2.0,x+w]);lines.1.extend([y,y+h/2.0,y+h]);}}
    let Some(g)=s.things.grab.as_mut() else{return};let find=|at:f32,size:f32,l:&[f32]|l.iter().flat_map(|v|[0.0,size/2.0,size].map(|o|(v-o-at,*v))).filter(|v|v.0.abs()<near).min_by(|a,b|a.0.abs().total_cmp(&b.0.abs()));
    if let Some((d,v))=find(g.to.0,size.0,&lines.0){g.to.0+=d;s.things.guides.push((true,v));}if let Some((d,v))=find(g.to.1,size.1,&lines.1){g.to.1+=d;s.things.guides.push((false,v));}
}}
/// Move every chosen object by the same way, as one step.
unsafe fn shift_all(hwnd:HWND,s:&mut State,dx:f32,dy:f32)->io::Result<()>{unsafe{
    let first=s.things.pick.as_ref().map(|p|p.cp);let list=chosen(hwnd,s);let mut v:Vec<i32>=first.into_iter().collect();v.extend(&s.things.more);
    slides::many(hwnd,s,list.into_iter().map(|(cp,o,_,x,y)|{let mut o=(*o).clone();o.place=Place{wrap:o.place.wrap,z:o.place.z,x:(x+dx).round() as i32,y:(y+dy).round() as i32,..Place::default()};(cp,o)}).collect())?;slides::choose(hwnd,s,&v);std::result::Result::Ok(())
}}
fn cm(v:f32)->String{format!("{:.2} cm",v*2.54/1440.0)}
pub(super) unsafe fn lost(hwnd:HWND,s:&mut State){unsafe{if s.things.grab.is_some(){cancel(hwnd,s);}}}
/// Whether the cursor is in the text of a shape.
pub(super) unsafe fn typing(s:&State)->bool{unsafe{!s.things.text.edit.is_null()&&(s.things.text.hold||{let f=GetFocus();f.is_null()||f==s.things.text.edit})}}
pub(super) unsafe fn cancel(hwnd:HWND,s:&mut State)->bool{unsafe{let had=s.things.grab.take().is_some()|s.things.draw.take().is_some()|s.things.trace.take().is_some()|std::mem::take(&mut s.things.crop);if had{ReleaseCapture();s.status.clear();repaint(hwnd,s);}had}}
pub(super) unsafe fn release(hwnd:HWND,s:&mut State,x:i32,y:i32)->bool{unsafe{
    let Some(g)=s.things.grab.take() else{return false};ReleaseCapture();s.status.clear();s.things.guides.clear();
    let done=(||{
        let Some(cp)=g.cp else{let shape=s.things.draw.take();let mut o=g.now.clone();let mut to=g.to;if let Some(t)=s.things.trace.take(){if !g.moved{return std::result::Result::Ok(());}let (a,w,h,q)=stroke(&t,15.0);o.w=w;o.h=h;o.kind=Kind::Shape(q);o.place.x=a.0.round() as i32;o.place.y=a.1.round() as i32;return add_float(hwnd,s,o,g.sheet,x,y);}let line=shape.as_ref().is_some_and(|s|shapes::connector(&s.preset));if !g.moved||!line&&(o.w<100||o.h<60){(o.w,o.h)=usual(shape.as_ref());o.fh=false;o.fv=false;to=g.at;}o.place.x=to.0.round() as i32;o.place.y=to.1.round() as i32;let write=boxy(&o);add_float(hwnd,s,o,g.sheet,x,y)?;if write{open_text(hwnd,s,None);}return std::result::Result::Ok(());};
        if !g.moved{if g.grip==Grip::Move&&boxy(&g.before)&&inside(hwnd,s,cp,&g.before,x,y){if !s.things.more.is_empty(){slides::choose(hwnd,s,&[cp]);}if let Some(n)=["pic","chart","tbl"].iter().position(|k|*k==g.before.tag.ph).filter(|_|g.before.shape().is_some_and(|q|q.text.text.is_empty())){PostMessageW(hwnd,WM_APP+22,n,0);}else{open_text(hwnd,s,Some((x,y)));}}return std::result::Result::Ok(());}
        if g.grip==Grip::Move&&!s.things.more.is_empty()&&g.before.floats(){return shift_all(hwnd,s,g.to.0-g.at.0,g.to.1-g.at.1);}let mut o=g.now.clone();if matches!(g.grip,Grip::Size(_))&&o.shape().is_some_and(|s|s.text.grow){o.h=o.h.max(crate::box_text::needed(&o));}
        if g.grip==Grip::Move&&!o.floats(){
            // In line with the text: drop it at the nearest character.
            let (_,to)=pages::hit(hwnd,s,x,y);if to==cp||to==cp+1{return std::result::Result::Ok(());}let img=selected(s.edit).ok_or_else(||io::Error::other("The object could not be moved."))?;return change(hwnd,s,|s|{select_range(s.edit,cp,cp+1);send(s.edit,0xc2,1,wide("").as_ptr() as isize);let to=if to>cp{to-1}else{to};select_range(s.edit,to,to);insert_picture(s.edit,img)?;select_range(s.edit,to,to+1);std::result::Result::Ok(())});
        }
        if o.floats()&&(g.to!=g.at||g.grip==Grip::Move){o.place=Place{wrap:o.place.wrap,z:o.place.z,x:g.to.0.round() as i32,y:g.to.1.round() as i32,..Place::default()};}if s.book.is_some(){return put(hwnd,s,cp,o);}
        let home=pages::spot(hwnd,s,cp).map(|p|p.sheet);if o.floats()&&home!=Some(g.sheet){return change(hwnd,s,|s|{select_range(s.edit,cp,cp+1);send(s.edit,0xc2,1,wide("").as_ptr() as isize);let mut to=s.pages.get(g.sheet).map_or(0,|r|r.min);if to>cp{to-=1;}select_range(s.edit,to,to);insert_picture(s.edit,objects::image(o)?)?;select_range(s.edit,to,to+1);std::result::Result::Ok(())});}
        put(hwnd,s,cp,o)
    })();if let Err(e)=done{s.status=e.to_string();}repaint(hwnd,s);true
}}
fn usual(s:Option<&Shape>)->(i32,i32){match s.map(|s|s.preset.as_str()){Some(p) if shapes::connector(p)=>(2160,1080),Some("textBox")=>(3600,1000),Some("rect"|"roundRect")=>(2592,1440),_=>(1800,1800)}}

// ---- changing the document
/// Run an edit of the text control and bring pages, selection and picture up to date.
pub(super) unsafe fn change(hwnd:HWND,s:&mut State,f:impl FnOnce(&mut State)->io::Result<()>)->io::Result<()>{unsafe{
    s.view.changing+=1;let r=f(s);s.view.changing-=1;stale(s.edit);s.things.version=s.things.version.wrapping_add(1);if r.is_ok(){s.dirty=true;}
    if s.view.changing==0{s.pages.clear();ensure_pages(s);refresh(hwnd,s);pages::sync(hwnd,s,false);s.outline_dirty=true;count(s);}repaint(hwnd,s);r
}}
/// Replace the object at a position, as one step that can be undone.
pub(super) unsafe fn put(hwnd:HWND,s:&mut State,cp:i32,mut o:Object)->io::Result<()>{unsafe{
    // An equation has no size of its own: a larger box means larger letters.
    if let Some(e)=o.equation(){let n=crate::equation::object(e.clone())?;let k=o.h as f32/n.h as f32;let mut e=e.clone();if (k-1.0).abs()>0.01{e.size=((e.size as f32*k).round() as u16).clamp(8,400);}o=crate::equation::object(e)?;}
    if s.book.is_some(){return sheets::put(hwnd,s,vec![(cp,o)]);}let img=objects::image(o)?;change(hwnd,s,|s|{let c=crate::text_control::core(s.edit).filter(|c|c.s.units.get(cp.max(0) as usize)==Some(&65532)).ok_or_else(||io::Error::other("The object could not be changed."))?;c.replace_object(cp as usize,img);crate::text_control::report(s.edit);std::result::Result::Ok(())})
}}
/// Replace a stretch of text with objects, as one step.
unsafe fn swap(hwnd:HWND,s:&mut State,at:Range,list:Vec<Object>)->io::Result<()>{unsafe{
    let mut d=Document::from_text("");for o in list{d.paragraphs[0].runs.push(Run{text:"\u{fffc}".into(),style:Style{image:Some(objects::image(o)?),..Style::default()}});}
    change(hwnd,s,|s|{select_range(s.edit,at.min,at.max);insert_doc(s.edit,&d)?;select_range(s.edit,at.min,at.min+1);std::result::Result::Ok(())})
}}
/// The box around a turned object.
fn reach(o:&Object,x:f32,y:f32)->(f32,f32,f32,f32){[0,2,4,6].iter().map(|i|objects::turn(o,o.w as f32*CORNERS[*i as usize].0,o.h as f32*CORNERS[*i as usize].1)).fold((f32::MAX,f32::MAX,f32::MIN,f32::MIN),|b,p|(b.0.min(x+p.0),b.1.min(y+p.1),b.2.max(x+p.0),b.3.max(y+p.1)))}
/// The chosen floating objects with their places: (position in the text, object, sheet, x, y).
unsafe fn chosen(hwnd:HWND,s:&State)->Vec<(i32,Arc<Object>,usize,f32,f32)>{unsafe{let Some(p)=&s.things.pick else{return vec![]};floats(s.edit).iter().filter(|f|f.cp==p.cp||s.things.more.contains(&f.cp)).filter_map(|f|{let q=seen(hwnd,s,f.cp,&f.object)?;Some((f.cp,f.object.clone(),q.sheet,q.x,q.y))}).collect()}}
fn bad(s:&str)->io::Error{io::Error::other(s)}
/// Shapes as parts of one box; inner groups are taken apart first.
fn join(list:&[(Arc<Object>,f32,f32)],free:bool)->io::Result<(Object,f32,f32)>{
    let b=list.iter().map(|(o,x,y)|reach(o,*x,*y)).reduce(|a,b|(a.0.min(b.0),a.1.min(b.1),a.2.max(b.2),a.3.max(b.3))).ok_or_else(||bad("Nothing is selected."))?;let mut parts=vec![];
    for (o,x,y) in list{for (p,px,py) in apart(o,*x,*y)?{let (shape,inner)=match p.kind{Kind::Shape(s)=>(s,None),Kind::Equation(_) if !free=>return Err(bad("Equations cannot be part of a group.")),_=>(Shape::named("rect"),Some(Box::new(p.clone())))};parts.push(objects::Part{x:(px-b.0).round() as i32,y:(py-b.1).round() as i32,w:p.w,h:p.h,rot:p.rot,fh:p.fh,fv:p.fv,shape,inner});}}
    if parts.len()>300{return Err(bad("A group can have up to 300 parts."));}let (w,h)=(((b.2-b.0).round() as i32).max(20),((b.3-b.1).round() as i32).max(20));std::result::Result::Ok((Object::new(w,h,Kind::Group{w,h,parts,layout:String::new()}),b.0,b.1))
}
/// The single objects of a group and where each one is.
fn apart(o:&Object,x:f32,y:f32)->io::Result<Vec<(Object,f32,f32)>>{
    let Kind::Group{w,h,parts,..}=&o.kind else{return std::result::Result::Ok(vec![(o.clone(),x,y)])};let (kx,ky)=(o.w as f32/(*w).max(1) as f32,o.h as f32/(*h).max(1) as f32);
    std::result::Result::Ok(parts.iter().map(|p|{let (pw,ph)=(p.w as f32*kx,p.h as f32*ky);let c=objects::turn(o,p.x as f32*kx+pw/2.0,p.y as f32*ky+ph/2.0);let mut n=Object::new((pw.round() as i32).max(1),(ph.round() as i32).max(1),p.inner.as_ref().map_or_else(||Kind::Shape(p.shape.clone()),|i|i.kind.clone()));let turn=if o.fh!=o.fv{-p.rot}else{p.rot};n.rot=(turn+o.rot).rem_euclid(360.0);n.fh=p.fh!=o.fh;n.fv=p.fv!=o.fv;(n,x+c.0-pw/2.0,y+c.1-ph/2.0)}).collect())
}
pub(super) unsafe fn group(hwnd:HWND,s:&mut State)->io::Result<()>{unsafe{
    let mut list=chosen(hwnd,s);if list.len()<2{return Err(bad("Hold Shift and click the other shapes first, then choose Group."));}if list.iter().any(|v|v.2!=list[0].2){return Err(bad("The shapes have to be on the same page."));}
    list.sort_by_key(|v|(v.1.place.wrap,v.1.place.z));let (mut o,x,y)=join(&list.iter().map(|v|(v.1.clone(),v.3,v.4)).collect::<Vec<_>>(),s.deck.is_some()||s.book.is_some())?;let top=&list.last().unwrap().1.place;o.place=Place{wrap:top.wrap,z:top.z,x:x.round() as i32,y:y.round() as i32,..Place::default()};
    let mut at:Vec<i32>=list.iter().map(|v|v.0).collect();if s.book.is_some(){return sheets::swap(hwnd,s,&at,vec![o]);}at.sort();let (a,b)=(at[0],at[at.len()-1]+1);if b-a==at.len() as i32{return swap(hwnd,s,Range{min:a,max:b},vec![o]);}
    objects::image(o.clone())?;s.view.changing+=1;for cp in at[1..].iter().rev(){select_range(s.edit,*cp,*cp+1);send(s.edit,0xc2,1,wide("").as_ptr() as isize);}s.view.changing-=1;swap(hwnd,s,Range{min:a,max:a+1},vec![o])
}}
pub(super) unsafe fn ungroup(hwnd:HWND,s:&mut State)->io::Result<()>{unsafe{
    let k=s.things.pick.clone().filter(|k|matches!(k.object.kind,Kind::Group{..})).ok_or_else(||bad("Select a group first."))?;let q=seen(hwnd,s,k.cp,&k.object).ok_or_else(||bad("The group is not on a page yet."))?;let z=if k.object.floats(){k.object.place.z}else{next_z(s.edit)};let wrap=if k.object.floats(){k.object.place.wrap}else{FRONT};
    let list=apart(&k.object,q.x,q.y)?.into_iter().enumerate().map(|(i,(mut o,x,y))|{o.place=Place{wrap,z:z+i as i64,x:x.round() as i32,y:y.round() as i32,..Place::default()};o}).collect::<Vec<_>>();if s.book.is_some(){return sheets::swap(hwnd,s,&[k.cp],list);}let n=list.len();swap(hwnd,s,Range{min:k.cp,max:k.cp+1},list)?;s.things.more=(1..n as i32).map(|i|k.cp+i).collect();repaint(hwnd,s);std::result::Result::Ok(())
}}
/// Line up or spread out the chosen objects; a single one goes by the page margins.
unsafe fn line_up(hwnd:HWND,s:&mut State,how:usize)->io::Result<()>{unsafe{
    let mut list=chosen(hwnd,s);if list.is_empty(){return Err(bad("Choose In front of text or Behind text first."));}if list.iter().any(|v|v.2!=list[0].2){return Err(bad("The objects have to be on the same page."));}let one=list.len()==1;if one&&s.book.is_some(){return Err(bad("Hold Shift and click the other objects first."));}let b:Vec<_>=list.iter().map(|v|reach(&v.1,v.3,v.4)).collect();
    let p=here(s);let all=if one{(p.left as f32,p.top as f32,(p.width-p.right) as f32,(p.height-p.bottom) as f32)}else{b.iter().copied().reduce(|a,b|(a.0.min(b.0),a.1.min(b.1),a.2.max(b.2),a.3.max(b.3))).unwrap()};
    let mut by:Vec<(f32,f32)>=b.iter().map(|b|match how{0=>(all.0-b.0,0.0),1=>((all.0+all.2-b.0-b.2)/2.0,0.0),2=>(all.2-b.2,0.0),3=>(0.0,all.1-b.1),4=>(0.0,(all.1+all.3-b.1-b.3)/2.0),5=>(0.0,all.3-b.3),_=>(0.0,0.0)}).collect();
    if how>5{if list.len()<3{return Err(bad("Select three or more objects to spread them out."));}let side=how==6;let span=|i:usize|if side{(b[i].0,b[i].2)}else{(b[i].1,b[i].3)};let mut order:Vec<usize>=(0..b.len()).collect();order.sort_by(|x,y|(span(*x).0+span(*x).1).total_cmp(&(span(*y).0+span(*y).1)));let (from,to)=if side{(all.0,all.2)}else{(all.1,all.3)};let gap=(to-from-(0..b.len()).map(|i|span(i).1-span(i).0).sum::<f32>())/(b.len()-1) as f32;let mut at=from;for i in order{let d=at-span(i).0;by[i]=if side{(d,0.0)}else{(0.0,d)};at+=span(i).1-span(i).0+gap;}}
    let more=s.things.more.clone();let first=s.things.pick.as_ref().map(|p|p.cp);if s.book.is_some(){let v=list.drain(..).zip(by).map(|(v,d)|{let mut o=(*v.1).clone();o.place.x=(v.3+d.0).round() as i32;o.place.y=(v.4+d.1).round() as i32;(v.0,o)}).collect();return sheets::put(hwnd,s,v);}s.view.changing+=1;let mut done=std::result::Result::Ok(());for (v,d) in list.drain(..).zip(by){if d.0.abs()<1.0&&d.1.abs()<1.0{continue;}let mut o=(*v.1).clone();o.place=Place{wrap:o.place.wrap,z:o.place.z,x:(v.3+d.0).round() as i32,y:(v.4+d.1).round() as i32,..Place::default()};done=put(hwnd,s,v.0,o);if done.is_err(){break;}}s.view.changing-=1;
    if let Some(cp)=first{select_range(s.edit,cp,cp+1);}change(hwnd,s,|_|done)?;s.things.more=more;repaint(hwnd,s);std::result::Result::Ok(())
}}
unsafe fn next_z(edit:HWND)->i64{unsafe{floats(edit).iter().map(|f|f.object.place.z).max().unwrap_or(0).max(1024)+1024}}
/// A floating object is anchored to a paragraph on the sheet where it is shown.
unsafe fn add_float(hwnd:HWND,s:&mut State,o:Object,sheet:usize,x:i32,y:i32)->io::Result<()>{unsafe{
    if s.book.is_some(){return sheets::add(hwnd,s,vec![(o,vec![])]);}let raw=raw_units(s.edit)?;let (frame,cp)=pages::hit(hwnd,s,x,y);let mut cp=if frame==sheet{start(&raw,cp as usize)}else{s.pages.get(sheet).map_or(0,|p|p.min)};
    // Tables keep only text, so the anchor goes in front of them.
    while let Some(i)=raw[..(cp.max(0) as usize).min(raw.len())].iter().rposition(|u|matches!(*u,65529|65531)).filter(|i|raw[*i]==65529){cp=i as i32;if i==0||raw[i-1]!=13||i>1&&raw[i-2]!=65531{break;}cp=raw[..i-1].iter().rposition(|u|*u==65529).map_or(0,|v|v as i32);}
    let img=objects::image(o)?;change(hwnd,s,|s|{select_range(s.edit,cp,cp);insert_picture(s.edit,img)?;select_range(s.edit,cp,cp+1);std::result::Result::Ok(())})
}}
/// Insert at the cursor, in line with the text.
pub(super) unsafe fn insert(hwnd:HWND,s:&mut State,o:Object)->io::Result<()>{unsafe{
    if s.deck.is_some(){return slides::insert(hwnd,s,o);}if s.book.is_some(){return sheets::insert(hwnd,s,o,vec![]);}
    let img=objects::image(o)?;change(hwnd,s,|s|{let to=selection(s.edit).max;select_range(s.edit,to,to);insert_picture(s.edit,img)?;let at=selection(s.edit).max-1;select_range(s.edit,at,at+1);std::result::Result::Ok(())})
}}
/// Change the selected object.
unsafe fn edit(hwnd:HWND,p:*mut State,f:impl FnOnce(&mut Object)){unsafe{let s=&mut *p;let Some(k)=s.things.pick.clone() else{s.status="Select a shape, picture, chart or diagram first.".into();return};let mut o=(*k.object).clone();f(&mut o);if o!=*k.object&&let Err(e)=put(hwnd,s,k.cp,o){s.status=e.to_string();}}}
fn each_shape(o:&mut Object,mut f:impl FnMut(&mut Shape)){match &mut o.kind{Kind::Shape(s)=>f(s),Kind::Group{parts,..}=>for p in parts{f(&mut p.shape);},_=>{}}}
fn each_line(o:&mut Object,mut f:impl FnMut(&mut crate::objects::Line)){if let Kind::Picture(p)=&mut o.kind{f(&mut p.line);}else{each_shape(o,|s|f(&mut s.line));}}
pub(super) const LOOKS:u8=24;
pub(super) fn look_name(i:u8)->&'static str{["Outline","Outline","Outline","Outline","Outline","Outline","Light","Light","Light","Light","Light","Light","Solid","Solid","Solid","Solid","Solid","Solid","Shaded","Shaded","Shaded","Shaded","Shaded","Shaded"][i as usize%24]}
/// Ready-made looks: four kinds of finish in six colours.
pub(super) fn look(s:&mut Shape,n:u8){
    let c=[0x262626,0x2f6fd0,0xdd6b20,0x2f9e62,0x8a4fc7,0xc0392b][n as usize%6];let line=|c,w|crate::objects::Line{on:true,color:c,width:w,dash:s.line.dash,head:s.line.head,tail:s.line.tail};let open=shapes::open(&s.preset);
    let fill=|c:u32,to:Option<u32>|Fill{on:!open,color:c,to,angle:90,clear:0};
    match n/6{0=>{s.line=line(c,6);s.fill=fill(WHITE,None);s.text.color=c;s.shadow=false;}1=>{s.line=line(c,3);s.fill=fill(blend(c,WHITE,82),None);s.text.color=blend(c,0,35);s.shadow=false;}2=>{s.line=line(blend(c,0,25),if open{9}else{3});s.fill=fill(c,None);s.text.color=WHITE;s.shadow=false;}_=>{s.line=line(blend(c,0,20),if open{12}else{2});s.fill=fill(blend(c,WHITE,22),Some(blend(c,0,18)));s.text.color=WHITE;s.shadow=true;}}
    s.text.raw.clear();let c=s.text.color;s.text.restyle(|l|l.color=c);
}

// ---- typing into shapes
pub(super) unsafe fn begin_text(hwnd:HWND,s:&mut State,first:Option<char>){unsafe{open_text(hwnd,s,None);let e=s.things.text.edit;if !e.is_null()&&let Some(c)=first{SendMessageW(e,WM_CHAR,c as usize,0);}}}
/// The words of a shape as a small document, and back.
fn to_words(t:&Text)->Document{
    let looks=t.looks();let mut each=looks.iter().flat_map(|s|std::iter::repeat_n(s,s.len));let mut last=&looks[0];let mut d=Document::default();
    for (n,l) in t.text.split('\n').enumerate(){let mut q=Paragraph{align:[Align::Left,Align::Center,Align::Right,Align::Justify][t.align_of(n) as usize%4],..Paragraph::default()};let level=entry(l).map(|e|e.0);if let Some(e)=level{q.spacing.left=HANG as i32*(e as i32+1);q.spacing.first=-HANG as i32;}if n>0{q.spacing.before=t.gap;}if t.lead>0{q.spacing.line=240*t.lead/100;}let mut skip=level.unwrap_or(0);
        let style=|s:&Span|Style{bold:s.bold,italic:s.italic,underline:s.underline,strike:s.strike,size:s.size,font:s.font.clone(),color:s.color,..Style::default()};let mut from=None;
        for c in l.chars(){let s=each.next().unwrap_or(last);last=s;if skip>0&&c=='\t'{skip-=1;continue;}let c=if c=='\u{b}'{'\n'}else{c};if from.is_some_and(|f|std::ptr::eq(f,s)){q.runs.last_mut().unwrap().text.push(c);}else{q.runs.push(Run{text:c.to_string(),style:style(s)});from=Some(s);}}
        if q.runs.is_empty(){q.runs.push(Run{text:String::new(),style:style(last)});}each.next();d.paragraphs.push(q);}d
}
fn from_words(d:&Document,t:&mut Text){
    let mut text=String::new();let mut spans:Vec<Span>=vec![];let mut aligns=vec![];
    for (n,p) in d.paragraphs.iter().enumerate(){if n>0{text.push('\n');if let Some(l)=spans.last_mut(){l.len+=1;}else{spans.push(Span{len:1,..t.looks().remove(0)});}}let from=text.len();let deep=if entry(&p.runs.iter().map(|r|r.text.as_str()).collect::<String>()).is_some(){((p.spacing.left as f32/HANG).round() as i32-1).clamp(0,8) as usize}else{0};let mut lead="\t".repeat(deep);
        for r in &p.runs{let words=std::mem::take(&mut lead)+&r.text.replace(['\r','\u{fffc}'],"").replace('\n',"\u{b}");let s=&r.style;spans.push(Span{len:words.chars().count(),font:s.font.clone(),size:s.size,color:s.color,bold:s.bold,italic:s.italic,underline:s.underline,strike:s.strike});text.push_str(&words);}
        let a=match p.align{Align::Left=>0,Align::Center=>1,Align::Right=>2,Align::Justify=>3};for _ in text[from..].split('\n'){aligns.push(a);}}
    t.text=text;if !t.text.is_empty(){t.set_looks(spans);}t.set_aligns(aligns);
}
/// What stands in the box now. An empty box keeps the look chosen for the next letter.
unsafe fn words(e:HWND,old:&Text)->Text{unsafe{
    let mut t=old.clone();t.raw.clear();if let std::result::Result::Ok(d)=extract(e){from_words(&d,&mut t);}if t.text.is_empty(){let s=from_cf(&char_fmt(e));t.spans.clear();t.font=s.font;t.size=s.size;t.color=s.color;t.bold=s.bold;t.italic=s.italic;}t
}}
/// The control with the words of a shape while they are edited.
pub(super) fn text_edit(s:&State)->Option<HWND>{(!s.things.text.edit.is_null()).then_some(s.things.text.edit)}
/// Whether a shape is there for its words: one click puts the cursor into it.
fn boxy(o:&Object)->bool{o.shape().is_some_and(|s|s.preset=="textBox"||(s.text.grow||!o.tag.ph.is_empty())&&!shapes::connector(&s.preset))}
/// Whether a point of the window is well inside a box, not on its edge.
unsafe fn inside(hwnd:HWND,s:&State,cp:i32,o:&Object,x:i32,y:i32)->bool{unsafe{let Some(q)=seen(hwnd,s,cp,o) else{return false};let (a,b)=objects::unturned(o,(x as f32-q.left)/q.k-q.x,(y as f32-q.top)/q.k-q.y);let e=(6.0*GetDpiForWindow(hwnd).max(96) as f32/96.0/q.k).min(o.h as f32/4.0);a>e&&b>e&&a<o.w as f32-e&&b<o.h as f32-e}}
/// Write into the selected shape. `at` is where the mouse asked for the cursor.
pub(super) unsafe fn open_text(hwnd:HWND,s:&mut State,at:Option<(i32,i32)>){unsafe{
    end_text(hwnd,s,true);let Some(p)=s.things.pick.clone() else{return};let Some(q)=p.object.shape().filter(|q|!shapes::connector(&q.preset)) else{return};let mut t=q.text.clone();
    // A list on a slide starts with its first mark.
    if t.text.is_empty()&&let Some(m)=entry(&p.object.tag.hint){t.text=p.object.tag.hint.chars().take(m.0+m.1).collect();t.spans.clear();t.paras.clear();}
    let back=if q.fill.on{let c=q.fill.to.map_or(q.fill.color,|to|blend(q.fill.color,to,50));if q.fill.clear>0{blend(c,WHITE,q.fill.clear)}else{c}}else if s.deck.is_some(){slides::ground(s)}else{WHITE};
    let e=CreateWindowExW(0,wide("RICHEDIT50W").as_ptr(),wide("").as_ptr(),WS_CHILD|WS_CLIPSIBLINGS|(ES_MULTILINE|ES_AUTOVSCROLL|ES_WANTRETURN|ES_NOHIDESEL) as u32,0,0,300,100,hwnd,20usize as HMENU,GetModuleHandleW(null()),null());if e.is_null(){return;}
    send(e,EM_EXLIMITTEXT,0,20000);send(e,WM_USER+67,0,rgb(back) as isize);send(e,0xd3,3,0);zoomed(e,s);
    if stream_in(e,&docx::to_rtf(&to_words(&t))).is_err(){DestroyWindow(e);return;}
    if t.text.is_empty(){let mut f=cf();f.mask=CFM_FACE|CFM_SIZE|CFM_COLOR|CFM_BOLD|CFM_ITALIC;f.effects=if t.bold{CFM_BOLD}else{0}|if t.italic{CFM_ITALIC}else{0};f.height=t.size as i32*10;f.color=rgb(t.color);for (d,v) in f.face.iter_mut().zip(wide(&t.font)){*d=v;}for all in [0,4,1]{send(e,EM_SETCHARFORMAT,all,&f as *const _ as isize);}}
    // Reading the words puts the size back to 100 percent.
    zoomed(e,s);send(e,0xCD,0,0);let start=words(e,&t);s.things.text=Typing{edit:e,cp:p.cp,live:None,start,hold:false,spot:RECT{left:0,top:0,right:0,bottom:0}};SetWindowSubclass(e,Some(text_proc),1,hwnd as usize);fitted(hwnd,s);
    let len=text_units(e).map_or(0,|v|v.len()) as i32;select_range(e,len,len);
    if let Some((x,y))=at{let mut q=POINT{x,y};MapWindowPoints(hwnd,e,&mut q,1);let c=send(e,0xD7,0,&q as *const _ as isize) as i32;let c=c.clamp(0,len);select_range(e,c,c);}
    if s.tab==7{s.tab=0;}ShowWindow(e,SW_SHOWNA);SetWindowPos(e,HWND_TOP,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);SetFocus(e);s.status="Click outside the box or press Esc when done. Drag its edge to move it.".into();repaint(hwnd,s);
}}
/// Words are written in the size the slide is shown in.
unsafe fn zoomed(e:HWND,s:&State){unsafe{{let z=if s.deck.is_some(){slides::zoom(s).max(2) as f32/100.0}else if let Some(d)=&s.book{d.zoom() as f32/100.0}else{let (mut n,mut d)=(0u32,0u32);send(s.edit,WM_USER+224,&mut n as *mut _ as usize,&mut d as *mut _ as isize);if n==0||d==0{return;}n as f32/d as f32};let (n,d)=(1..=64).map(|d|((d as f32*z).round().max(1.0),d as f32)).filter(|v|v.0<=64.0).min_by(|a,b|(a.0/a.1-z).abs().total_cmp(&(b.0/b.1-z).abs())).unwrap_or((1.0,1.0));send(e,WM_USER+225,n as usize,d as isize);}}}
/// Give the box the height its words need, and the control the place of the words.
unsafe fn fitted(hwnd:HWND,s:&mut State){unsafe{
    let e=s.things.text.edit;let Some(p)=s.things.pick.clone().filter(|p|!e.is_null()&&p.cp==s.things.text.cp) else{return};let Some(q)=p.object.shape() else{return};let t=words(e,&q.text);let mut more=0.0f32;
    for round in 0..3{let f=shapes::text_box(&q.preset);let mut o=(*p.object).clone();
    if t.grow{if let Some(q)=o.shape_mut(){q.text=t.clone();}o.h=(o.h.max(crate::box_text::needed(&o))+more as i32).min(31680);}if let Some(q)=o.shape_mut(){q.text.text.clear();q.text.raw.clear();q.text.spans.clear();}
    let Some(v)=seen(hwnd,s,p.cp,&o) else{return};let (w,h)=(o.w as f32,o.h as f32);let i=q.text.edges();let u=GetDpiForWindow(hwnd).max(96) as f32/96.0;let room=((f.3-f.1)*h-i.1-i.3).max(60.0);let across=((f.2-f.0)*w-i.0-i.2).max(60.0);
    let tall=crate::box_text::height(&t,across);let off=match t.valign{1=>(room-tall)/2.0,2=>room-tall,_=>0.0}.max(0.0);let (x,y)=v.px(w*f.0+i.0,h*f.1+i.1+off);
    // Screen letters are a little wider than drawn ones, so the control uses some of the empty edge too.
    let pad=i.0*0.7*v.k;let x=x-match t.align{1=>pad/2.0,2=>pad,_=>0.0};
    // One line more than needed would not fit; a little slack keeps the control from scrolling.
    let r=RECT{left:x.round() as i32,top:y.round() as i32,right:(across*v.k+pad).max(40.0*u) as i32,bottom:((room-off).max(tall)*v.k+u).max(18.0*u) as i32};
    if (r.left,r.top,r.right,r.bottom)!=(s.things.text.spot.left,s.things.text.spot.top,s.things.text.spot.right,s.things.text.spot.bottom){s.things.text.spot=r;SetWindowPos(e,null_mut(),r.left,r.top,r.right,r.bottom,SWP_NOZORDER|SWP_NOACTIVATE);}
    let zero=POINT{x:0,y:0};send(e,WM_USER+222,0,&zero as *const _ as isize);
    // When a word still slips to the next line, the box shows that line for as long as one writes.
    let hidden=bottom_of(e,&t,v.k)-r.bottom as f32;if t.grow&&round<2&&hidden>4.0*u{more+=hidden/v.k;continue;}
    if s.things.text.live.as_ref().is_none_or(|l|**l!=o){s.things.text.live=Some(Arc::new(o));InvalidateRect(canvas(s),null(),0);}InvalidateRect(hwnd,null(),0);break;}
}}
/// Where the last line of the control ends, in pixels.
unsafe fn bottom_of(e:HWND,t:&Text,k:f32)->f32{unsafe{let n=text_units(e).map_or(0,|v|v.len());let mut q=POINT{x:0,y:0};send(e,0xD6,&mut q as *mut _ as usize,n as isize);let size=t.looks().last().map_or(t.size,|l|l.size);q.y as f32+size as f32*10.0*1.17*k}}
unsafe extern "system" fn text_proc(e:HWND,msg:u32,wp:WPARAM,lp:LPARAM,_:usize,parent:usize)->LRESULT{unsafe{
    let h=parent as HWND;let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State;if p.is_null()||(*p).things.text.edit!=e{return DefSubclassProc(e,msg,wp,lp);}let ctrl=GetKeyState(VK_CONTROL as i32)<0&&GetKeyState(VK_MENU as i32)>=0;
    match msg{
        WM_KEYDOWN if wp==VK_ESCAPE as usize=>{end_text(h,&mut *p,true);SetFocus(typing_place(&*p));return 0;},
        WM_KEYDOWN if ctrl&&(48..=90).contains(&wp)=>{let cmd=match wp as u8{b'A'=>{send(e,0xb1,0,-1);return 0;},b'V'=>{SendMessageW(e,WM_PASTE,0,0);return 0;},b'C'|b'X'|b'Z'|b'Y'=>None,b'B'=>Some(Cmd::Bold),b'I'=>Some(Cmd::Italic),b'U'=>Some(Cmd::Underline),b'L'=>Some(Cmd::Left),b'E'=>Some(Cmd::Center),b'R'=>Some(Cmd::Right),b'J'=>Some(Cmd::Justify),
            _=>{end_text(h,&mut *p,true);let edit=typing_place(&*p);SetFocus(edit);SendMessageW(edit,msg,wp,lp);return 0;}};if let Some(cmd)=cmd{command(h,p,cmd);return 0;}},
        WM_KEYDOWN if wp==VK_RETURN as usize&&!ctrl&&GetKeyState(VK_SHIFT as i32)>=0&&next_entry(e,false)=>{fitted(h,&mut *p);return 0;},
        WM_KEYDOWN if wp==VK_BACK as usize&&!ctrl&&next_entry(e,true)=>{let mut m:MSG=std::mem::zeroed();PeekMessageW(&mut m,e,WM_CHAR,WM_CHAR,PM_REMOVE);fitted(h,&mut *p);return 0;},
        WM_KEYDOWN if wp==VK_TAB as usize&&!ctrl=>{deeper(e,GetKeyState(VK_SHIFT as i32)<0);fitted(h,&mut *p);return 0;},WM_CHAR if wp==9=>return 0,
        WM_CHAR if wp==27||ctrl&&wp<32&&wp!=10&&wp!=13=>return 0,
        WM_PASTE=>{send(e,WM_USER+64,13,0);fitted(h,&mut *p);return 0;},
        WM_MOUSEWHEEL=>{end_text(h,&mut *p,true);let edit=typing_place(&*p);SetFocus(edit);SendMessageW(h,msg,wp,lp);return 0;},
        WM_KILLFOCUS=>{PostMessageW(h,WM_APP+20,0,0);},
        WM_RBUTTONUP|WM_CONTEXTMENU=>{(*p).things.text.hold=true;let n=dropdown::simple(h,&["Cut","Copy","Paste","Select all"],None,None);if IsWindow(e)==0{return 0;}(*p).things.text.hold=false;SetFocus(e);match n{Some(0)=>{SendMessageW(e,WM_CUT,0,0);},Some(1)=>{SendMessageW(e,WM_COPY,0,0);},Some(2)=>{SendMessageW(e,WM_PASTE,0,0);},Some(3)=>{send(e,0xb1,0,-1);},_=>{}}return 0;},
        _=>{}
    }
    let r=DefSubclassProc(e,msg,wp,lp);if IsWindow(e)!=0&&(*p).things.text.edit==e{if matches!(msg,WM_KEYDOWN|WM_CHAR|WM_CUT|WM_CLEAR|WM_UNDO|WM_SETTEXT|0x10f){fitted(h,&mut *p);}else if msg==WM_LBUTTONUP{InvalidateRect(h,null(),0);}}r
}}
pub(super) unsafe fn end_text(hwnd:HWND,s:&mut State,keep:bool){unsafe{
    let e=s.things.text.edit;if e.is_null(){return;}let pick=s.things.pick.clone().filter(|p|p.cp==s.things.text.cp);let now=pick.as_ref().and_then(|p|p.object.shape()).map(|q|words(e,&q.text));let t=std::mem::take(&mut s.things.text);DestroyWindow(e);s.status.clear();
    if keep&&let (Some(p),Some(now))=(pick,now)&&now!=t.start{let mut o=(*p.object).clone();if let Some(l)=&t.live{o.h=l.h;}if let Some(q)=o.shape_mut(){q.text=now;if entry(&q.text.text).is_some_and(|m|m.0+m.1>=q.text.text.trim_end().chars().count().max(m.0+m.1)&&q.text.text.chars().skip(m.0+m.1).all(char::is_whitespace))&&!p.object.tag.hint.is_empty(){q.text.text.clear();q.text.spans.clear();q.text.paras.clear();}if !q.fill.on&&s.deck.is_none(){q.text.restyle(|s|if s.color==WHITE{s.color=0;});}}slides::settle(&mut o);if o.shape().is_some_and(|q|q.text.grow){o.h=p.object.h.max(crate::box_text::needed(&o)).min(31680);}if let Err(e)=put(hwnd,s,p.cp,o){s.status=e.to_string();}}repaint(hwnd,s);
}}
/// Commands of the Home tab for the words that are being written into a shape.
unsafe fn format_words(hwnd:HWND,p:*mut State,e:HWND,cmd:Cmd)->bool{unsafe{
    let now=char_fmt(e);let set=|f:&CharFormat|{send(e,EM_SETCHARFORMAT,1,f as *const _ as isize);};(*p).things.text.hold=true;let mut known=true;
    match cmd{
        Cmd::Bold|Cmd::Italic|Cmd::Underline|Cmd::Strike=>{let bit=match cmd{Cmd::Bold=>CFM_BOLD,Cmd::Italic=>CFM_ITALIC,Cmd::Strike=>CFM_STRIKE,_=>CFM_UNDERLINE};let mut f=cf();f.mask=bit;f.effects=if now.mask&bit!=0&&now.effects&bit!=0{0}else{bit};set(&f);},
        Cmd::Font=>if let Some(n)=dropdown::fonts(hwnd,&FONTS,FONTS.iter().position(|f|*f==from_cf(&now).font)){let mut f=cf();f.mask=CFM_FACE;for (d,v) in f.face.iter_mut().zip(wide(FONTS[n])){*d=v;}set(&f);},
        Cmd::Size=>if let Some(n)=dropdown::simple(hwnd,&SIZES,SIZES.iter().position(|v|v.parse::<i32>().ok()==Some(now.height/20)),Some(cmd)){let mut f=cf();f.mask=CFM_SIZE;f.height=SIZES[n].parse::<i32>().unwrap_or(11)*20;set(&f);},
        Cmd::Color=>if let Some(c)=dropdown::text_color(hwnd,&now){apply_swatch(e,false,Some(c.unwrap_or(0)));},
        Cmd::Left|Cmd::Center|Cmd::Right|Cmd::Justify=>{let mut f=pf();f.mask=8;f.alignment=match cmd{Cmd::Left=>1,Cmd::Center=>3,Cmd::Right=>2,_=>4};send(e,EM_SETPARAFORMAT,0,&f as *const _ as isize);},
        Cmd::ClearFormat=>{let t=&(*p).things.text.start;let mut f=cf();f.mask=CFM_BOLD|CFM_ITALIC|CFM_UNDERLINE|CFM_STRIKE|CFM_SIZE|CFM_FACE;f.height=t.size as i32*10;for (d,v) in f.face.iter_mut().zip(wide(&t.font)){*d=v;}set(&f);},
        Cmd::List=>bullets(e),
        Cmd::Undo=>{send(e,EM_UNDO,0,0);},Cmd::Redo=>{send(e,WM_USER+84,0,0);},Cmd::Cut=>{SendMessageW(e,WM_CUT,0,0);},Cmd::Copy=>{SendMessageW(e,WM_COPY,0,0);},Cmd::PasteText=>{SendMessageW(e,WM_PASTE,0,0);},
        c if restyles(c)=>(*p).status="This is not available inside a text box.".into(),_=>known=false
    }
    if (*p).things.text.edit!=e{return true;}(*p).things.text.hold=false;if known{SetFocus(e);fitted(hwnd,&mut *p);}known
}}
/// Turn the paragraphs of the selection into list entries, or back.
unsafe fn bullets(e:HWND){unsafe{
    let Some(raw)=raw_units(e).ok() else{return};let r=selection(e);let from=start(&raw,r.min.max(0) as usize);let to=(r.max.max(r.min+1)).min(raw.len() as i32);let mark:Vec<u16>=BULLET.encode_utf16().collect();
    let mut at=vec![from];for i in from..to{if raw[i as usize]==13&&i+1<to{at.push(i+1);}}let has=|i:i32|raw[i as usize..].starts_with(&mark);let off=at.iter().all(|i|has(*i));let mut moved=0;
    for i in at.iter().rev(){if !off&&has(*i){continue;}select_range(e,*i,if off{*i+2}else{*i});send(e,0xc2,1,wide(if off{""}else{BULLET}).as_ptr() as isize);moved+=if off{-2}else{2};let mut f=pf();f.mask=1|4;(f.start,f.offset)=if off{(0,0)}else{(0,HANG as i32)};select_range(e,*i,*i);send(e,EM_SETPARAFORMAT,0,&f as *const _ as isize);}
    let one=at.len()==1;select_range(e,if one{(r.max+moved).max(from)}else{from},(r.max+moved).max(from));
}}
/// Enter goes on with a list, or ends it at an empty entry; Backspace takes a whole mark away.
unsafe fn next_entry(e:HWND,back:bool)->bool{unsafe{
    let Some(raw)=raw_units(e).ok() else{return false};let r=selection(e);if back&&r.min!=r.max{return false;}let from=start(&raw,r.min.max(0) as usize);let end=raw[from as usize..].iter().position(|u|*u==13).map_or(raw.len(),|n|from as usize+n) as i32;
    let line=String::from_utf16_lossy(&raw[from as usize..end as usize]);let Some((_,n))=entry(&line).filter(|m|m.0==0) else{return false};let n=n as i32;let empty=line.encode_utf16().skip(n as usize).all(|u|u==32);
    if back&&r.min!=from+n||!back&&r.min<from+n{return false;}
    if back||empty&&r.max<=end{select_range(e,from,from+n);send(e,0xc2,1,wide("").as_ptr() as isize);let mut f=pf();f.mask=1|4;(f.start,f.offset)=(0,0);send(e,EM_SETPARAFORMAT,0,&f as *const _ as isize);return true;}
    let mark=line[..n as usize-2].parse::<u32>().ok().filter(|_|n>2).map_or_else(||line.chars().take(2).collect::<String>(),|v|format!("{}.\t",v+1));send(e,0xc2,1,wide(&format!("\r{mark}")).as_ptr() as isize);true
}}
/// Tab moves entries of a list to a deeper level, Shift+Tab back.
unsafe fn deeper(e:HWND,back:bool){unsafe{
    let Some(raw)=raw_units(e).ok() else{return};let r=selection(e);let from=start(&raw,r.min.max(0) as usize);let to=r.max.max(r.min+1).min(raw.len() as i32);let mut at=vec![from];for i in from..to{if raw[i as usize]==13&&i+1<to{at.push(i+1);}}
    for i in at{let end=raw[i as usize..].iter().position(|u|*u==13).map_or(raw.len(),|n|i as usize+n);if entry(&String::from_utf16_lossy(&raw[i as usize..end])).is_none(){continue;}select_range(e,i,i);let mut f=pf();send(e,EM_GETPARAFORMAT,0,&mut f as *mut _ as isize);let step=HANG as i32;let left=(f.start+f.offset+if back{-step}else{step}).clamp(step,step*9);f.mask=1|4;f.start=left-step;f.offset=step;send(e,EM_SETPARAFORMAT,0,&f as *const _ as isize);}
    select_range(e,r.min,r.max);
}}
/// Put a ready-made box on the page at the cursor, or in the middle of what is visible, and start writing.
pub(super) unsafe fn add_box(hwnd:HWND,p:*mut State,n:usize){unsafe{
    // Commands hold back updates until they end; the new box has to be selected before that.
    let held=std::mem::take(&mut (*p).view.changing);put_box(hwnd,p,n);(*p).view.changing=held;
}}
unsafe fn put_box(hwnd:HWND,p:*mut State,n:usize){unsafe{
    if n==12{new_shape(hwnd,p,"textBox");return;}let s=&mut *p;end_text(hwnd,s,true);if !pages::live(s){return;}ensure_pages(s);let mut o=objects::text_box(if n==13{0}else{n});let set=here(s);let col=pages::frame_width(set);if o.w>col{o.w=col;o.h=crate::box_text::needed(&o);}
    let done=if n==13{insert(hwnd,s,o)}else{
        let mut r:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut r);let u=GetDpiForWindow(hwnd).max(96) as i32;let top=(content_top(s)*u/96) as f32;let end=(r.bottom-60*u/96) as f32;let cp=selection(s.edit).max;let raw=raw_units(s.edit).unwrap_or_default();let from=start(&raw,cp.max(0) as usize);
        let empty=raw.get(from as usize).is_none_or(|u|*u==13);let line=if empty{80.0}else{(char_fmt(s.edit).height as f32*1.4).max(280.0)};let seen=pages::spot(hwnd,s,cp).filter(|q|q.y>=top&&q.y+line*q.k<end);
        let place=match seen{Some(q)=>Some((q.sheet,q.left,q.top,q.k,(q.y-q.top)/q.k+line)),None=>pages::sheet_under(hwnd,s,r.right/2,((top+end)/2.0) as i32).map(|(n,l,t,k)|(n,l,t,k,((top+end)/2.0-t)/k-o.h as f32/2.0))};let Some((sheet,left,above,k,y))=place else{return};
        o.place=Place{wrap:FRONT,z:next_z(s.edit),x:set.left+(col-o.w)/2,y:(y as i32).clamp(set.top.min(set.height-o.h).max(0),(set.height-set.bottom-o.h).max(set.top)),..Place::default()};
        // A box that would lie exactly over another one moves aside.
        while floats(s.edit).iter().any(|f|(f.object.place.x-o.place.x).abs()<60&&(f.object.place.y-o.place.y).abs()<60){o.place.x+=240;o.place.y+=240;}
        let at=((left+o.place.x as f32*k) as i32,(above+o.place.y as f32*k) as i32);add_float(hwnd,s,o,sheet,at.0,at.1)};
    if let Err(e)=done{s.status=e.to_string();return;}
    if let Some(k)=&s.things.pick&&let Some(q)=seen(hwnd,s,k.cp,&k.object){let mut r:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut r);let low=q.px(0.0,k.object.h as f32).1 as i32-(r.bottom-50*GetDpiForWindow(hwnd).max(96) as i32/96);if low>0{let to=s.view.scroll+low;pages::scroll_to(hwnd,s,to);}}
    open_text(hwnd,s,None);if let Some(e)=text_edit(s){send(e,0xb1,0,-1);}
}}
/// Font commands of the Home tab go to the text of the selected shape.
pub(super) unsafe fn format(hwnd:HWND,p:*mut State,cmd:Cmd)->bool{unsafe{
    if let Some(e)=text_edit(&*p){if format_words(hwnd,p,e,cmd){return true;}end_text(hwnd,&mut *p,true);}let Some(k)=(*p).things.pick.clone() else{return false};let first=match &k.object.kind{Kind::Shape(s)=>s.text.clone(),Kind::Group{parts,..}=>parts.first().map(|p|p.shape.text.clone()).unwrap_or_default(),Kind::Equation(e)=>{match cmd{Cmd::Size=>{let sizes=["8","9","10","11","12","14","16","18","20","24","28","32","36","48","60","72"];if let Some(n)=dropdown::simple(hwnd,&sizes,sizes.iter().position(|v|v.parse::<u16>().ok()==Some(e.size/2)),Some(cmd)){equation(hwnd,p,|e|e.size=sizes[n].parse::<u16>().unwrap_or(12)*2);}},
        Cmd::Color=>if let Some(v)=dropdown::tint(hwnd,cmd,"Automatic",Some(e.color),&[]){let c=if let dropdown::Tint::Color(c)=v{c}else{0};equation(hwnd,p,|e|e.color=c);},_=>return false}return true;},_=>return false};
    let free=k.object.floats();let line=first.looks().remove(0);let tall=std::cell::Cell::new(false);let do_it=|f:&dyn Fn(&mut Text)|edit(hwnd,p,|o|each_shape(o,|s|{f(&mut s.text);s.text.raw.clear();if s.text.grow&&!s.text.text.is_empty(){tall.set(true);}}));let grown=||if tall.get(){edit(hwnd,p,|o|if matches!(o.kind,Kind::Shape(_)){o.h=o.h.max(crate::box_text::needed(o));});};
    match cmd{Cmd::Bold=>do_it(&|t|t.restyle(|s|s.bold=!line.bold)),Cmd::Italic=>do_it(&|t|t.restyle(|s|s.italic=!line.italic)),Cmd::Underline=>do_it(&|t|t.restyle(|s|s.underline=!line.underline)),Cmd::Strike=>do_it(&|t|t.restyle(|s|s.strike=!line.strike)),
        Cmd::Left|Cmd::Center|Cmd::Right|Cmd::Justify if free=>{let a=match cmd{Cmd::Left=>0,Cmd::Center=>1,Cmd::Right=>2,_=>3};do_it(&|t|{t.align=a;t.paras.clear();});},
        Cmd::Font=>if let Some(n)=dropdown::fonts(hwnd,&FONTS,FONTS.iter().position(|f|*f==first.font)){do_it(&|t|t.restyle(|s|s.font=FONTS[n].into()));},
        Cmd::Size=>{let sizes=SIZES;if let Some(n)=dropdown::simple(hwnd,&sizes,sizes.iter().position(|v|v.parse::<u16>().ok()==Some(first.size/2)),Some(cmd)){let v=sizes[n].parse::<u16>().unwrap_or(11)*2;do_it(&|t|t.restyle(|s|s.size=v));}},
        Cmd::Color=>if let Some(v)=dropdown::tint(hwnd,cmd,"Automatic",Some(first.color),&[]){let c=if let dropdown::Tint::Color(c)=v{c}else{0};do_it(&|t|t.restyle(|s|s.color=c));},_=>return false}grown();true
}}
const SIZES:[&str;17]=["8","9","10","11","12","14","16","18","20","24","28","32","36","48","60","72","96"];
pub(super) const FONTS:[&str;15]=["Calibri","Arial","Times New Roman","Inter","Consolas","Georgia","Aptos","Cambria","Verdana","Tahoma","Trebuchet MS","Courier New","Segoe UI","Garamond","Palatino Linotype"];

// ---- clipboard
#[link(name="user32")]unsafe extern "system"{fn GetClipboardSequenceNumber()->u32;}
/// Remember what was copied with its objects and formatting; other programs get the usual text.
pub(super) unsafe fn copied(edit:HWND){unsafe{
    let r=selection(edit);let bytes=raw_units(edit).ok().filter(|v|v.get(r.min.max(0) as usize..r.max.max(0) as usize).is_some_and(|v|v.contains(&65532)&&!v.iter().any(|u|matches!(u,7|65529|65531)))).and_then(|_|{let mut b:Vec<u8>=vec![];let mut e=EditStream{cookie:&mut b as *mut _ as usize,error:0,callback:Some(write_cb)};send(edit,EM_STREAMOUT,2|0x8000,&mut e as *mut _ as isize);(e.error==0).then_some(b)});
    COPIED.with(|c|*c.borrow_mut()=bytes.map(|b|(0,b)));
}}
pub(super) unsafe fn copy_done(){unsafe{let n=GetClipboardSequenceNumber();COPIED.with(|c|if let Some(v)=c.borrow_mut().as_mut(){v.0=n;});}}
pub(super) unsafe fn paste(hwnd:HWND,s:&mut State)->Option<io::Result<()>>{unsafe{
    let n=GetClipboardSequenceNumber();let b=COPIED.with(|c|c.borrow().as_ref().filter(|v|v.0==n).map(|v|v.1.clone()))?;
    // A single floating object lands a little beside the original.
    let one=docx::pictures::rtf_images(&b).ok().filter(|v|v.len()==1).and_then(|v|v.into_iter().next()?.object).filter(|o|o.floats());
    Some(change(hwnd,s,|s|{let r=selection(s.edit);let from=r.min;if let Some(o)=one{let mut o=(*o).clone();o.place.x+=300;o.place.y+=300;o.place.z=next_z(s.edit);select_range(s.edit,r.max,r.max);insert_picture(s.edit,objects::image(o)?)?;select_range(s.edit,r.max,r.max+1);return std::result::Result::Ok(());}
        rtf_insert(s.edit,&b)?;let to=selection(s.edit).max;select_range(s.edit,if to==from+1{from}else{to},to);std::result::Result::Ok(())}))
}}
/// Arrow keys and typing while an object is selected.
pub(super) unsafe fn key(hwnd:HWND,p:*mut State,msg:u32,wp:usize)->bool{unsafe{
    let s=&mut *p;if msg==WM_CHAR&&!s.things.text.edit.is_null(){SendMessageW(s.things.text.edit,WM_CHAR,wp,0);return true;}if msg==WM_KEYDOWN&&wp==VK_ESCAPE as usize{if cancel(hwnd,s){return true;}if s.book.is_some()&&s.things.pick.is_some(){sheets::choose(hwnd,s,&[]);return true;}if let Some(k)=&s.things.pick{let at=k.cp+1;select_range(s.edit,at,at);return true;}return false;}
    let Some(k)=s.things.pick.clone() else{return false};let shape=k.object.shape().is_some_and(|q|!shapes::connector(&q.preset));
    if msg==WM_CHAR{if let Some(c)=char::from_u32(wp as u32).filter(|c|!c.is_control())&&shape{begin_text(hwnd,s,Some(c));return true;}return k.object.floats()&&wp!=8||wp==13;}
    if msg!=WM_KEYDOWN{return false;}if wp==VK_RETURN as usize||wp==VK_F2 as usize{if shape{begin_text(hwnd,s,None);}else if k.object.chart().is_some()||k.object.equation().is_some()||matches!(k.object.kind,Kind::Grid(_)){PostMessageW(hwnd,WM_APP+21,0,0);}return true;}
    if wp==VK_BACK as usize||wp==VK_DELETE as usize{command(hwnd,p,Cmd::Obj(Ob::Delete));return true;}
    if !k.object.floats(){return false;}let step=if GetKeyState(VK_CONTROL as i32)<0{15}else{120};let (dx,dy)=match wp as u16{VK_LEFT=>(-step,0),VK_RIGHT=>(step,0),VK_UP=>(0,-step),VK_DOWN=>(0,step),_=>return false};let Some(q)=seen(hwnd,s,k.cp,&k.object) else{return true};
    if !s.things.more.is_empty(){if let Err(e)=shift_all(hwnd,s,dx as f32,dy as f32){s.status=e.to_string();}return true;}
    let mut o=(*k.object).clone();o.place=Place{wrap:o.place.wrap,z:o.place.z,x:q.x.round() as i32+dx,y:q.y.round() as i32+dy,..Place::default()};if let Err(e)=put(hwnd,s,k.cp,o){s.status=e.to_string();}true
}}

// ---- charts and their data
pub(super) fn grid(c:&Chart)->Vec<Vec<String>>{let xy=charts::numeric(&c.kind);let mut v=vec![std::iter::once(if xy{"X values"}else{""}.to_owned()).chain(c.series.iter().map(|s|s.name.clone())).collect::<Vec<_>>()];for (i,n) in c.cats.iter().enumerate(){v.push(std::iter::once(n.clone()).chain(c.series.iter().map(|s|s.vals.get(i).copied().flatten().map_or(String::new(),|v|v.to_string()))).collect());}v}
pub(super) fn from_grid(c:&mut Chart,mut v:Vec<Vec<String>>)->io::Result<()>{
    while v.len()>1&&v.last().is_some_and(|r|r.iter().all(|t|t.trim().is_empty())){v.pop();}while v[0].len()>1&&v.iter().all(|r|r.last().is_none_or(|t|t.trim().is_empty())){for r in &mut v{r.pop();}}
    if v.len()<2||v[0].len()<2{return Err(io::Error::other("A chart needs at least one row and one column of numbers."));}if v[0].len()>41{return Err(io::Error::other("A chart can have up to 40 series."));}
    let mut series=vec![];for j in 1..v[0].len(){let mut vals=vec![];for (i,r) in v.iter().enumerate().skip(1){let t=r[j].trim();vals.push(match charts::number(t){Some(n)=>Some(n),None if t.is_empty()=>None,None=>return Err(io::Error::other(format!("\u{201c}{t}\u{201d} in row {} is not a number.",i+1)))});}series.push(Series{name:if v[0][j].trim().is_empty(){format!("Series {j}")}else{v[0][j].trim().into()},vals,color:c.series.get(j-1).and_then(|s|s.color)});}
    c.cats=v[1..].iter().map(|r|r[0].trim().to_owned()).collect();c.series=series;std::result::Result::Ok(())
}
/// Chart data from a table: names in the first column, numbers beside them.
pub(super) fn from_table(kind:&str,t:&Table)->io::Result<Chart>{
    let cells:Vec<Vec<String>>=t.rows.iter().map(|r|r.cells.iter().map(|c|c.paragraphs.iter().flat_map(|p|p.runs.iter()).map(|r|r.text.as_str()).collect::<String>().trim().to_owned()).collect()).collect();let cols=cells.iter().map(Vec::len).max().unwrap_or(0);
    if cols<2||cells.is_empty(){return Err(io::Error::other("The table needs names in the first column and numbers beside them."));}let year=|c:&String|charts::number(c).is_some_and(|v|(1900.0..=2100.0).contains(&v)&&v.fract()==0.0);let head=cells[0].iter().skip(1).all(|c|charts::number(c).is_none())||cells[0].iter().skip(1).all(year)&&!cells.iter().skip(1).all(|r|r.iter().skip(1).all(year));let body=&cells[if head{1}else{0}..];let mut c=Chart::sample(kind);c.title.clear();c.series.clear();c.cats=body.iter().map(|r|r.first().cloned().unwrap_or_default()).collect();
    for j in 1..cols{let v:Vec<Option<f64>>=body.iter().map(|r|r.get(j).and_then(|t|charts::number(t))).collect();if v.iter().any(Option::is_some)&&body.iter().zip(&v).all(|(r,v)|v.is_some()||r.get(j).is_none_or(|t|t.is_empty())){c.series.push(Series{name:if head{cells[0].get(j).cloned().unwrap_or_default()}else{format!("Series {j}")},vals:v,color:None});}}
    if c.series.is_empty(){return Err(io::Error::other("No column of this table contains only numbers."));}if c.series.len()==1&&!charts::round(kind){c.legend=0;c.title=c.series[0].name.clone();}std::result::Result::Ok(c)
}
pub(super) unsafe fn new_chart(hwnd:HWND,p:*mut State){unsafe{
    let Some(kind)=dropdown::charts(hwnd,Cmd::Chart,"") else{return};let s=&mut *p;let w=pages::frame_width(here(s)).min(8200);
    let table=active_row(s.edit).ok().and_then(|row|{let raw=raw_units(s.edit).ok()?;let nth=raw[..row.start].iter().enumerate().filter(|(i,u)|**u==65529&&(*i<2||raw[i-2]!=65531)).count();let first=row.start<2||raw[row.start-2]!=65531;let d=extract(s.edit).ok()?;let end=raw[row.start..].iter().enumerate().position(|(i,u)|*u==65531&&raw.get(row.start+i+2)!=Some(&65529)).map(|i|row.start+i+2)?;Some((d.tables.get(if first{nth}else{nth-1})?.clone(),end))});
    let from=table.is_some();let chart=match table{Some((t,end))=>match from_table(kind,&t){std::result::Result::Ok(c)=>{select_range(s.edit,end as i32,end as i32);c},Err(e)=>{s.status=e.to_string();return;}},None=>Chart::sample(kind)};
    match insert(hwnd,s,Object::new(w,w*9/16,Kind::Chart(chart))){std::result::Result::Ok(())=>s.status=if from{"Chart made from the table. Use the Chart tab to change it."}else{"Chart inserted with sample data. Choose Edit data to enter your own."}.into(),Err(e)=>s.status=e.to_string()}
}}
unsafe fn equation(hwnd:HWND,p:*mut State,f:impl FnOnce(&mut crate::equation::Equation)){unsafe{let Some(k)=(*p).things.pick.clone() else{return};let Some(mut e)=k.object.equation().cloned() else{return};f(&mut e);let done=crate::equation::object(e).and_then(|o|if o==*k.object{std::result::Result::Ok(())}else{put(hwnd,&mut *p,k.cp,o)});if let Err(e)=done{(*p).status=e.to_string();}}}
/// Ask for the line of an equation until it can be read.
unsafe fn ask_equation(hwnd:HWND,title:&str,mut text:String,size:u16,color:u32)->Option<Object>{unsafe{loop{let v=forms::ask(hwnd,title,"Fractions a/b, powers x^2, indexes x_i, roots sqrt(x) and root(3,x)\nsum_(i=1)^n, int_0^1, lim_(x->0), vec(v), matrix(a,b;c,d)\nNames such as alpha, pi, infinity and sin; words in \u{201c}quotation marks\u{201d}",&[Field::Area("Equation",text)])?;text=v[0].trim().to_owned();match crate::equation::object(crate::equation::Equation{text:text.clone(),size,color}){std::result::Result::Ok(o)=>return Some(o),Err(e)=>{MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide(title).as_ptr(),MB_ICONWARNING);}}}}}
pub(super) unsafe fn new_equation(hwnd:HWND,p:*mut State){unsafe{
    let Some(n)=dropdown::equations(hwnd,Cmd::Equation) else{return};let st=from_cf(&char_fmt((*p).edit));let size=if st.size<8{24}else{st.size};let o=if n==0{ask_equation(hwnd,"New equation",String::new(),size,st.color)}else{crate::equation::object(crate::equation::Equation{text:crate::equation::SAMPLES[n-1].1.into(),size,color:st.color}).ok()};let Some(o)=o else{return};if let Err(e)=insert(hwnd,&mut *p,o){(*p).status=e.to_string();}
}}
pub(super) unsafe fn new_shape(hwnd:HWND,p:*mut State,name:&str){unsafe{let s=&mut *p;s.things.crop=false;let mut q=Shape::named(name);if s.deck.is_some(){slides::suit(s,&mut q);}s.things.draw=Some(q);s.things.trace=(name=="freehand").then(Vec::new);s.status=if name=="freehand"{"Hold the mouse button and draw. End where you started to close the shape."}else{"Drag to draw it, or click for the usual size. Hold Shift to keep it even."}.into();repaint(hwnd,s);}}
pub(super) unsafe fn new_diagram(hwnd:HWND,p:*mut State){unsafe{
    let Some(layout)=dropdown::diagrams(hwnd,Cmd::Diagram) else{return};let Some(v)=forms::ask(hwnd,"New diagram","One item per line.",&[Field::Area("Items","First\nSecond\nThird".into())]) else{return};let items=lines(&v[0]);let s=&mut *p;let mut o=objects::diagram(layout,&items,&charts::PALETTES[0].1);fit(&mut o,pages::frame_width(here(s)));if let Err(e)=insert(hwnd,s,o){s.status=e.to_string();}
}}
fn lines(t:&str)->Vec<String>{let v:Vec<String>=t.lines().map(|l|l.trim().to_owned()).filter(|l|!l.is_empty()).take(12).collect();if v.is_empty(){vec!["Item".into()]}else{v}}
fn fit(o:&mut Object,w:i32){if o.w>w{o.h=o.h*w/o.w;o.w=w;}}
/// Any picture file, reduced to what a page needs.
pub(super) unsafe fn insert_file(hwnd:HWND,s:&mut State,path:&Path)->io::Result<()>{unsafe{
    if s.deck.is_some(){return slides::insert_file(hwnd,s,path);}if s.book.is_some(){return sheets::insert_file(hwnd,s,path);}
    if fs::metadata(path)?.len()>60*1024*1024{return Err(io::Error::other("Pictures can be up to 60 MB."));}let png=objects::to_png(&fs::read(path)?)?;let img=docx::Image::new(png,pages::frame_width(here(s)))?;change(hwnd,s,|s|{let to=selection(s.edit).max;select_range(s.edit,to,to);insert_picture(s.edit,img)?;let at=selection(s.edit).max-1;select_range(s.edit,at,at+1);std::result::Result::Ok(())})
}}

// ---- ribbon commands
fn size_value(t:&str)->Option<i32>{let t=t.trim().to_lowercase().replace(',',".");let (n,k)=if let Some(n)=t.strip_suffix("cm"){(n,1440.0/2.54)}else if let Some(n)=t.strip_suffix("mm"){(n,1440.0/25.4)}else if let Some(n)=t.strip_suffix("in").or(t.strip_suffix('"')){(n,1440.0)}else if let Some(n)=t.strip_suffix("pt"){(n,20.0)}else{(t.as_str(),1440.0/2.54)};n.trim().parse::<f64>().ok().filter(|v|v.is_finite()&&*v>0.0).map(|v|(v*k).round().clamp(20.0,31680.0) as i32)}
pub(super) unsafe fn act(hwnd:HWND,p:*mut State,ob:Ob){unsafe{
    end_text(hwnd,&mut *p,true);refresh(hwnd,&mut *p);let cmd=Cmd::Obj(ob);let Some(k)=(*p).things.pick.clone() else{(*p).status="Select a shape, picture, chart or diagram first.".into();return};let o=&k.object;let pop=|list:&[&str],active:Option<usize>|dropdown::simple(hwnd,list,active,Some(cmd));
    match ob{
        Ob::Words=>begin_text(hwnd,&mut *p,None),
        Ob::TextPlace=>if let Some(n)=pop(&["Left","Centre","Right","Top","Middle","Bottom","Turn text on its side (on/off)"],None){edit(hwnd,p,|o|each_shape(o,|s|{match n{0..=2=>{s.text.align=n as u8;s.text.paras.clear();},3..=5=>s.text.valign=n as u8-3,_=>s.text.vertical=!s.text.vertical}s.text.raw.clear();}));},
        Ob::Change=>if let Some(n)=dropdown::shapes(hwnd,cmd,false){edit(hwnd,p,|o|match &mut o.kind{Kind::Shape(s)=>{let q=Shape::named(n);s.free=None;s.adj.clear();let (was,open)=(shapes::open(&s.preset),shapes::open(&q.preset));s.preset=q.preset.clone();if open{s.fill.on=false;s.line.on=true;}else if was{s.fill=q.fill;s.line.head=0;s.line.tail=0;}},Kind::Picture(q)=>q.shape=if n=="rect"||shapes::open(preset_of(n)){String::new()}else{n.into()},_=>{}});},
        Ob::Fill=>{let now=match &o.kind{Kind::Shape(s)=>s.fill.clone(),Kind::Group{parts,..}=>parts[0].shape.fill.clone(),_=>return};match dropdown::tint(hwnd,cmd,"No fill",now.on.then_some(now.color),&["Gradient","Transparency"]){
            Some(dropdown::Tint::None)=>edit(hwnd,p,|o|each_shape(o,|s|s.fill.on=false)),Some(dropdown::Tint::Color(c))=>edit(hwnd,p,|o|each_shape(o,|s|if !shapes::open(&s.preset){s.fill=Fill{on:true,color:c,to:None,angle:90,clear:s.fill.clear};})),
            Some(dropdown::Tint::Extra(0))=>if let Some(n)=pop(&["No gradient","Darker downwards","Lighter downwards","Darker to the right","Darker towards the corner","To another colour"],None){let to=if n==5{match dropdown::tint(hwnd,cmd,"White",now.to,&[]){Some(dropdown::Tint::Color(c))=>c,Some(_)=>WHITE,None=>return}}else{0};edit(hwnd,p,|o|each_shape(o,|s|if s.fill.on||n>0&&!shapes::open(&s.preset){let c=s.fill.color;s.fill.on=true;(s.fill.to,s.fill.angle)=match n{0=>(None,90),1=>(Some(blend(c,0,45)),90),2=>(Some(blend(c,WHITE,60)),90),3=>(Some(blend(c,0,45)),0),4=>(Some(blend(c,0,45)),45),_=>(Some(to),90)};}));},
            Some(_)=>if let Some(n)=pop(&["Solid","15%","30%","50%","70%","85%"],None){edit(hwnd,p,|o|each_shape(o,|s|s.fill.clear=[0,15,30,50,70,85][n]));},None=>{}}},
        Ob::Line=>{let now=match &o.kind{Kind::Shape(s)=>s.line.clone(),Kind::Group{parts,..}=>parts[0].shape.line.clone(),Kind::Picture(q)=>q.line.clone(),_=>return};let ends=o.shape().is_some_and(|s|shapes::open(&s.preset));match dropdown::tint(hwnd,cmd,"No outline",now.on.then_some(now.color),if ends{&["Weight","Dashes","Arrows"]}else{&["Weight","Dashes"]}){
            Some(dropdown::Tint::None)=>edit(hwnd,p,|o|each_line(o,|l|l.on=false)),Some(dropdown::Tint::Color(c))=>edit(hwnd,p,|o|each_line(o,|l|{l.on=true;l.color=c;})),
            Some(dropdown::Tint::Extra(0))=>{const W:[i32;10]=[1,2,3,4,6,9,12,18,24,36];if let Some(n)=pop(&["\u{bc} pt","\u{bd} pt","\u{be} pt","1 pt","1\u{bd} pt","2\u{bc} pt","3 pt","4\u{bd} pt","6 pt","9 pt"],W.iter().position(|w|*w==now.width)){edit(hwnd,p,|o|each_line(o,|l|{l.on=true;l.width=W[n];}));}},
            Some(dropdown::Tint::Extra(1))=>if let Some(n)=pop(&["Solid","Dashes","Dots","Dash and dot","Long dashes"],Some(now.dash as usize)){edit(hwnd,p,|o|each_line(o,|l|{l.on=true;l.dash=n as u8;}));},
            Some(_)=>if let Some(n)=pop(&["No arrows","Arrow at the end","Arrow at the start","Arrows at both ends","Open arrow at the end","Dot at the end","Dots at both ends","Diamond at the end"],None){let (a,b)=[(0,0),(0,1),(1,0),(1,1),(0,2),(0,3),(3,3),(0,4)][n];edit(hwnd,p,|o|each_line(o,|l|{l.on=true;l.head=a;l.tail=b;}));},None=>{}}},
        Ob::Shadow=>edit(hwnd,p,|o|if let Kind::Picture(q)=&mut o.kind{q.shadow=!q.shadow;}else{let on=match &o.kind{Kind::Group{parts,..}=>parts[0].shape.shadow,Kind::Shape(s)=>s.shadow,_=>false};each_shape(o,|s|s.shadow=!on);}),
        Ob::Looks=>if let Some(n)=dropdown::looks(hwnd,cmd){edit(hwnd,p,|o|each_shape(o,|s|look(s,n)));},
        Ob::Turn=>if let Some(n)=pop(&["Turn right 90\u{b0}","Turn left 90\u{b0}","Flip left to right","Flip top to bottom","Remove rotation","Other angle"],None){let mut angle=o.rot;if n==5{let Some(v)=forms::ask(hwnd,"Rotation","Degrees, clockwise.",&[Field::Line("Angle",format!("{}",o.rot))]) else{return};let Some(a)=v[0].trim().trim_end_matches('\u{b0}').parse::<f32>().ok().filter(|a|a.is_finite()) else{(*p).status="Enter the angle as a number.".into();return};angle=a;}
            edit(hwnd,p,|o|match n{0=>o.rot=(o.rot+90.0)%360.0,1=>o.rot=(o.rot+270.0)%360.0,2=>o.fh=!o.fh,3=>o.fv=!o.fv,4=>{o.rot=0.0;o.fh=false;o.fv=false;},_=>o.rot=angle.rem_euclid(360.0)});},
        Ob::Wrap=>if let Some(n)=pop(&["In line with text","Text flows around","In front of text","Behind text"],Some(match o.place.wrap{objects::AROUND=>1,FRONT=>2,BEHIND=>3,_=>0})){let s=&mut *p;let q=seen(hwnd,s,k.cp,o);let z=next_z(s.edit);edit(hwnd,p,|o|if n==0{o.place=Place::default();}else{let wrap=[objects::AROUND,FRONT,BEHIND][(n as usize-1).min(2)];if o.floats(){o.place.wrap=wrap;}else{let (x,y)=q.map_or((1440.0,1440.0),|q|(q.x,q.y));o.place=Place{wrap,x:x.round() as i32,y:y.round() as i32,z,..Place::default()};}});},
        Ob::Where=>if (*p).book.is_none()&&let Some(n)=pop(&["Top left","Top centre","Top right","Middle left",if (*p).deck.is_some(){"Centre of the slide"}else{"Centre of the page"},"Middle right","Bottom left","Bottom centre","Bottom right"],None){let z=next_z((*p).edit);if (*p).deck.is_some(){let (w,h)=((*p).setup.width,(*p).setup.height);edit(hwnd,p,|o|{o.place.x=(w-o.w)*(n%3) as i32/2;o.place.y=(h-o.h)*(n/3) as i32/2;});return;}edit(hwnd,p,|o|o.place=Place{wrap:if o.floats(){o.place.wrap}else{FRONT},hrel:1,vrel:1,halign:(n%3) as u8+1,valign:(n/3) as u8+1,z:if o.floats(){o.place.z}else{z},..Place::default()});},
        Ob::Order=>{if !o.floats(){(*p).status="Choose In front of text or Behind text first; objects in the text line do not overlap.".into();return;}if let Some(n)=pop(&["Bring to front","Bring forward","Send backward","Send to back"],None){let mut z:Vec<i64>=floats((*p).edit).iter().filter(|f|f.cp!=k.cp&&f.object.place.wrap==o.place.wrap&&((*p).deck.is_none()||pages::frame_of(&*p,f.cp)==(*p).view.active)).map(|f|f.object.place.z).collect();z.sort();let me=o.place.z;
            let to=match n{0=>z.last().map_or(me,|v|v+1024),3=>z.first().map_or(me,|v|(v-1024).max(1)),1=>{let up:Vec<_>=z.iter().filter(|v|**v>=me).collect();match up[..]{[]=>me,[a]=>a+1024,[a,b,..]=>(a+b)/2+(a==b) as i64}},_=>{let down:Vec<_>=z.iter().rev().filter(|v|**v<=me).collect();match down[..]{[]=>me,[a]=>(a-1024).max(1),[a,b,..]=>(a+b)/2}}};edit(hwnd,p,|o|o.place.z=to);}},
        Ob::Size=>{let c=|v:i32|format!("{:.2} cm",v as f64*2.54/1440.0);let Some(v)=forms::ask(hwnd,"Size","cm, mm, in or pt.",&[Field::Line("Width",c(o.w)),Field::Line("Height",c(o.h)),Field::Check("Keep proportions",matches!(o.kind,Kind::Picture(_)))]) else{return};
            let (Some(mut w),Some(mut h))=(size_value(&v[0]),size_value(&v[1])) else{(*p).status="Enter width and height as numbers.".into();return};if v[2]=="1"{if v[0]!=c(o.w)||v[1]==c(o.h){h=(o.h as i64*w as i64/o.w.max(1) as i64).clamp(20,31680) as i32;}else{w=(o.w as i64*h as i64/o.h.max(1) as i64).clamp(20,31680) as i32;}}edit(hwnd,p,|o|{if v[0]!=c(o.w)||v[1]!=c(o.h){o.w=w;o.h=h;}});},
        Ob::Alt=>if let Some(v)=forms::ask(hwnd,"Alternative text","Read aloud to people who cannot see it.",&[Field::Area("Description",o.alt.clone())]){edit(hwnd,p,|o|o.alt=v[0].trim().chars().take(1000).collect());},
        Ob::Delete=>{let s=&mut *p;let mut all=s.things.more.clone();all.push(k.cp);all.sort();if s.book.is_some(){if let Err(e)=sheets::remove(hwnd,s,&all){s.status=e.to_string();}return;}if let Err(e)=change(hwnd,s,|s|{for cp in all.iter().rev(){select_range(s.edit,*cp,*cp+1);send(s.edit,0xc2,1,wide("").as_ptr() as isize);}std::result::Result::Ok(())}){s.status=e.to_string();}},
        Ob::Crop=>if let Some(n)=pop(&["Crop by dragging the edges","Square","4 : 3","16 : 9","3 : 4","Remove the crop"],None){if n==0{(*p).things.crop=true;(*p).status="Drag the edges inwards. Press Esc when done.".into();repaint(hwnd,&*p);}else{edit(hwnd,p,|o|{let (w,h)=(o.w as f32,o.h as f32);if let Kind::Picture(q)=&mut o.kind{let c=q.crop.map(|v|v as f32/100000.0);let (tw,th)=(w/(1.0-c[0]-c[2]).max(0.01),h/(1.0-c[1]-c[3]).max(0.01));if n==5{q.crop=[0;4];o.w=tw.round() as i32;o.h=th.round() as i32;}else{let r=[1.0,4.0/3.0,16.0/9.0,0.75][n-1];let (nw,nh)=if w/h>r{(h*r,h)}else{(w,w/r)};let (a,b)=(((w-nw)/2.0/tw*100000.0) as i32,((h-nh)/2.0/th*100000.0) as i32);q.crop=[q.crop[0]+a,q.crop[1]+b,q.crop[2]+a,q.crop[3]+b];o.w=nw.round() as i32;o.h=nh.round() as i32;}}});}},
        Ob::Tune=>{let Kind::Picture(q)=&o.kind else{return};if let Some(n)=pop(&["Brighter","Darker","More contrast","Less contrast","Black and white tones (on/off)","Exact values","Remove corrections"],None){let mut exact=(q.light,q.contrast);if n==5{let Some(v)=forms::ask(hwnd,"Corrections","From -100 to 100.",&[Field::Line("Brightness",q.light.to_string()),Field::Line("Contrast",q.contrast.to_string())]) else{return};let f=|t:&str|t.trim().trim_end_matches('%').parse::<i32>().ok().filter(|v|v.abs()<=100);let (Some(a),Some(b))=(f(&v[0]),f(&v[1])) else{(*p).status="Enter numbers from -100 to 100.".into();return};exact=(a,b);}
            edit(hwnd,p,|o|if let Kind::Picture(q)=&mut o.kind{match n{0=>q.light=(q.light+10).min(100),1=>q.light=(q.light-10).max(-100),2=>q.contrast=(q.contrast+10).min(100),3=>q.contrast=(q.contrast-10).max(-100),4=>q.gray=!q.gray,5=>(q.light,q.contrast)=exact,_=>{q.light=0;q.contrast=0;q.gray=false;}}});}},
        Ob::Swap=>if let Some(path)=picture_dialog(hwnd){match fs::read(&path).and_then(|b|objects::to_png(&b)).and_then(|b|{let (w,h)=docx::pictures::dimensions(&b)?;std::result::Result::Ok((objects::keep(&b),w,h))}){std::result::Result::Ok((id,w,h))=>edit(hwnd,p,|o|if let Kind::Picture(q)=&mut o.kind{q.source=id;q.crop=[0;4];o.h=(o.w as i64*h as i64/w.max(1) as i64).clamp(20,31680) as i32;}),Err(e)=>(*p).status=e.to_string()}},
        Ob::Reset=>{let Kind::Picture(q)=&o.kind else{return};let size=objects::source(q.source).and_then(|b|docx::pictures::dimensions(&b).ok()).unwrap_or((400,300));let max=pages::frame_width(here(&*p));edit(hwnd,p,|o|if let Kind::Picture(q)=&mut o.kind{*q=Picture{source:q.source,crop:[0;4],light:0,contrast:0,gray:false,line:crate::objects::Line{on:false,color:0,..Default::default()},shape:String::new(),shadow:false};o.rot=0.0;o.fh=false;o.fv=false;let k=(max as f64/(size.0 as f64*15.0)).min(1.0);o.w=(size.0 as f64*15.0*k).round().max(20.0) as i32;o.h=(size.1 as f64*15.0*k).round().max(20.0) as i32;});},
        Ob::Export=>if let Some(path)=protect::pick(hwnd,true,"picture.png","png","PNG picture (*.png)\0*.png\0\0"){let r=objects::pixels(o,300.0/1440.0).and_then(|v|v.png(true)).and_then(|b|docx::atomic_write(&path,&b));(*p).status=match r{std::result::Result::Ok(())=>format!("Saved {}.",path.file_name().unwrap_or_default().to_string_lossy()),Err(e)=>format!("The picture could not be saved: {e}")};},
        Ob::Group=>if let Err(e)=group(hwnd,&mut *p){(*p).status=e.to_string();},Ob::Ungroup=>if let Err(e)=ungroup(hwnd,&mut *p){(*p).status=e.to_string();},
        Ob::LineUp=>if let Some(n)=pop(&["Left edges","Centres, side to side","Right edges","Top edges","Middles, up and down","Bottom edges","Equal gaps, side to side","Equal gaps, up and down"],None)&&let Err(e)=line_up(hwnd,&mut *p,n){(*p).status=e.to_string();},
        Ob::Data if matches!(o.kind,Kind::Grid(_))=>{hf::enter_grid(hwnd,p,k.cp,None);},
        Ob::Data if o.equation().is_some()=>{let e=o.equation().unwrap();if let Some(n)=ask_equation(hwnd,"Equation",e.text.clone(),e.size,e.color)&&n!=**o&&let Err(e)=put(hwnd,&mut *p,k.cp,n){(*p).status=e.to_string();}},
        Ob::Data=>{let Some(c)=o.chart() else{return};if (*p).book.is_some()&&sheets::chart_data(hwnd,p){return;}let mut data=grid(c);loop{let Some(v)=forms::sheet(hwnd,"Chart data",data) else{return};let mut n=c.clone();match from_grid(&mut n,v.clone()){std::result::Result::Ok(())=>{edit(hwnd,p,|o|o.kind=Kind::Chart(n));return;},Err(e)=>{MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Chart data").as_ptr(),MB_ICONWARNING);data=v;}}}},
        Ob::Kind=>{let Some(c)=o.chart() else{return};if let Some(k)=dropdown::charts(hwnd,cmd,&c.kind){edit(hwnd,p,|o|if let Kind::Chart(c)=&mut o.kind{if charts::numeric(k)&&!charts::numeric(&c.kind){for (i,n) in c.cats.iter_mut().enumerate(){if charts::number(n).is_none(){*n=(i+1).to_string();}}}if charts::round(k)&&c.legend==0{c.legend=2;}c.kind=k.into();});}},
        Ob::Colors=>if let Some(n)=dropdown::palettes(hwnd,cmd,o.chart().map(|c|c.palette)){edit(hwnd,p,|o|match &mut o.kind{Kind::Chart(c)=>{c.palette=n;for s in &mut c.series{s.color=None;}},Kind::Group{parts,..}=>{let k=&charts::PALETTES[n as usize].1;let mut i=0;for q in parts.iter_mut().filter(|q|!shapes::connector(&q.shape.preset)&&q.shape.fill.color!=0xa6a6a6){q.shape.fill.color=k[i%8];q.shape.fill.to=None;i+=1;}},_=>{}});},
        Ob::Style=>{let Some(c)=o.chart() else{return};if let Some(n)=dropdown::chart_looks(hwnd,cmd,&c.kind,c.look){edit(hwnd,p,|o|if let Kind::Chart(c)=&mut o.kind{c.look=n;});}},
        Ob::Legend=>{let Some(c)=o.chart() else{return};if let Some(n)=pop(&["No legend","Below","Right","Above","Left"],Some(c.legend as usize)){edit(hwnd,p,|o|if let Kind::Chart(c)=&mut o.kind{c.legend=n as u8;});}},
        Ob::Parts=>{let Some(c)=o.chart() else{return};let num=|v:Option<f64>|v.map_or(String::new(),|v|v.to_string());let pie=charts::round(&c.kind);let mut f=vec![Field::Line("Title",c.title.clone())];if !pie{f.extend([Field::Line("Below the axis",c.xt.clone()),Field::Line("Beside the axis",c.yt.clone()),Field::Line("Lowest value",num(c.low)),Field::Line("Highest value",num(c.high))]);}f.push(Field::Check("Show values",c.labels));if !pie{f.push(Field::Check("Grid lines",c.grid));}
            let Some(v)=forms::ask(hwnd,"Titles and elements","Leave a value empty for automatic.",&f) else{return};edit(hwnd,p,|o|if let Kind::Chart(c)=&mut o.kind{c.title=v[0].trim().into();if pie{c.labels=v[1]=="1";}else{c.xt=v[1].trim().into();c.yt=v[2].trim().into();c.low=charts::number(&v[3]);c.high=charts::number(&v[4]);if c.low.zip(c.high).is_some_and(|(a,b)|a>=b){c.low=None;c.high=None;}c.labels=v[5]=="1";c.grid=v[6]=="1";}});},
        Ob::Flip=>{let Some(c)=o.chart() else{return};if charts::numeric(&c.kind)||c.cats.len()>40{(*p).status="Rows and columns of this chart cannot be swapped.".into();return;}edit(hwnd,p,|o|if let Kind::Chart(c)=&mut o.kind{let cats=c.series.iter().map(|s|s.name.clone()).collect();let series=c.cats.iter().enumerate().map(|(i,n)|Series{name:n.clone(),vals:c.series.iter().map(|s|s.vals.get(i).copied().flatten()).collect(),color:None}).collect();c.cats=cats;c.series=series;if c.legend==0&&c.series.len()>1{c.legend=1;}});},
        Ob::Items if matches!(&o.kind,Kind::Group{layout,..} if layout.is_empty())=>{let Kind::Group{parts,..}=&o.kind else{return};let with:Vec<usize>=(0..parts.len()).filter(|i|parts[*i].inner.is_none()&&!parts[*i].shape.text.text.trim().is_empty()).collect();if with.is_empty(){(*p).status="There is no text in this group. Ungroup it to add some.".into();InvalidateRect(hwnd,null(),0);return;}
            let old=with.iter().map(|i|parts[*i].shape.text.text.replace('\n',"\u{21b5}")).collect::<Vec<_>>();let Some(v)=forms::ask(hwnd,"Text of the group","One line for each shape. \u{21b5} starts a new line in a shape.",&[Field::Area("Text",old.join("\n"))]) else{return};let new:Vec<String>=v[0].replace('\r',"").trim_end_matches('\n').split('\n').map(str::to_owned).collect();
            if new.len()!=old.len(){(*p).status=format!("Keep one line for each of the {} shapes with text.",old.len());InvalidateRect(hwnd,null(),0);return;}
            edit(hwnd,p,|o|if let Kind::Group{parts,..}=&mut o.kind{for ((i,a),b) in with.iter().zip(&old).zip(&new){if a!=b{let t=&mut parts[*i].shape.text;let mut look=t.looks().remove(0);t.text=b.replace('\u{21b5}',"\n");look.len=t.text.chars().count();t.raw.clear();t.set_looks(vec![look]);}}});},
        Ob::Items|Ob::Layout=>{let Kind::Group{parts,layout,..}=&o.kind else{return};let mut items=objects::items(parts);let mut to=layout.clone();if ob==Ob::Items{let Some(v)=forms::ask(hwnd,"Diagram items","One item per line, up to 12.",&[Field::Area("Items",items.join("\n"))]) else{return};items=lines(&v[0]);}else{let Some(n)=dropdown::diagrams(hwnd,cmd) else{return};to=n.into();}
            let colors:Vec<u32>=parts.iter().filter(|q|!shapes::connector(&q.shape.preset)&&q.shape.fill.color!=0xa6a6a6).map(|q|q.shape.fill.color).collect();let mut colors=if colors.is_empty(){charts::PALETTES[0].1.to_vec()}else{colors};if colors.len()<items.len(){let all=charts::PALETTES.iter().find(|q|q.1[..colors.len().min(8)]==colors[..colors.len().min(8)]).map_or(charts::PALETTES[0].1,|q|q.1);colors=all.to_vec();}
            edit(hwnd,p,|o|{let mut n=objects::diagram(&to,&items,&colors);let same=to==*layout;if same{n.w=o.w;n.h=o.h;}else{fit(&mut n,o.w);}n.alt=o.alt.clone();n.place=o.place.clone();*o=n;});},
    }
}}
/// The menu for whatever is under the pointer.
pub(super) unsafe fn menu(hwnd:HWND,p:*mut State,x:i32,y:i32){unsafe{
    let s=&mut *p;if !pages::live(s){return;}end_text(hwnd,s,true);if let Some((cp,_))=under(hwnd,s,x,y){if s.things.pick.as_ref().map(|k|k.cp)!=Some(cp)&&!s.things.more.contains(&cp){select_range(s.edit,cp,cp+1);pages::sync(hwnd,s,false);refresh(hwnd,s);}}else{let (_,cp)=pages::hit(hwnd,s,x,y);let r=selection(s.edit);if cp<r.min||cp>r.max||s.things.pick.is_some(){select_range(s.edit,cp,cp);pages::sync(hwnd,s,false);refresh(hwnd,s);}}
    let mut list:Vec<(&str,Cmd)>=vec![("Cut",Cmd::Cut),("Copy",Cmd::Copy),("Paste",Cmd::PasteText)];
    if let Some(k)=s.things.pick.as_ref().filter(|k|k.object.equation().is_none()){match &k.object.kind{Kind::Equation(_)|Kind::Grid(_)=>{},Kind::Shape(q)=>{if !shapes::connector(&q.preset){list.push(("Edit text",Cmd::Obj(Ob::Words)));list.push(("Fill",Cmd::Obj(Ob::Fill)));}list.push(("Outline",Cmd::Obj(Ob::Line)));list.push(("Change shape",Cmd::Obj(Ob::Change)));},Kind::Chart(_)=>list.extend([("Edit data",Cmd::Obj(Ob::Data)),("Change chart type",Cmd::Obj(Ob::Kind)),("Titles and elements",Cmd::Obj(Ob::Parts))]),Kind::Picture(_) if k.object.tag.media.is_some()=>list.extend([("Play or stop",Cmd::Sl(slides::Sl::Clip(1))),("Cut",Cmd::Sl(slides::Sl::Clip(6))),("Cover picture",Cmd::Sl(slides::Sl::Clip(9))),("Save the file as",Cmd::Sl(slides::Sl::Clip(10)))]),Kind::Picture(_)=>list.extend([("Crop",Cmd::Obj(Ob::Crop)),("Replace picture",Cmd::Obj(Ob::Swap)),("Save as picture",Cmd::Obj(Ob::Export))]),Kind::Group{layout,..}=>{if layout=="table"{list.push(("Edit table",Cmd::Obj(Ob::Items)));}else if !layout.is_empty(){list.extend([("Edit items",Cmd::Obj(Ob::Items)),("Change layout",Cmd::Obj(Ob::Layout))]);}list.push(("Ungroup",Cmd::Obj(Ob::Ungroup)));}}if !s.things.more.is_empty(){list.extend([("Group",Cmd::Obj(Ob::Group)),("Line up",Cmd::Obj(Ob::LineUp))]);}
        if s.deck.is_none()&&s.book.is_none(){list.push(("Text wrapping",Cmd::Obj(Ob::Wrap)));}list.extend([("Order",Cmd::Obj(Ob::Order)),("Size",Cmd::Obj(Ob::Size)),("Alternative text",Cmd::Obj(Ob::Alt)),("Delete",Cmd::Obj(Ob::Delete))]);}
    else if s.things.pick.is_some(){list.extend([("Edit equation",Cmd::Obj(Ob::Data)),("Save as picture",Cmd::Obj(Ob::Export)),("Delete",Cmd::Obj(Ob::Delete))]);}
    else if s.things.table{list.extend([("Insert row above",Cmd::Grid(grid_ui::Go::RowAbove)),("Insert row below",Cmd::Grid(grid_ui::Go::RowBelow)),("Insert column left",Cmd::Grid(grid_ui::Go::ColLeft)),("Insert column right",Cmd::Grid(grid_ui::Go::ColRight)),("Delete row",Cmd::Grid(grid_ui::Go::RowDelete)),("Delete column",Cmd::Grid(grid_ui::Go::ColDelete)),("Cell colour",Cmd::Grid(grid_ui::Go::Shade)),("Borders",Cmd::Grid(grid_ui::Go::Borders))]);}
    else if s.deck.is_some(){list.extend([("New slide",Cmd::Sl(slides::Sl::New)),("Layout",Cmd::Sl(slides::Sl::Layout)),("Background",Cmd::Sl(slides::Sl::Back)),("Notes",Cmd::Sl(slides::Sl::Notes)),("Slide show from here",Cmd::Sl(slides::Sl::ShowHere))]);}
    else{list.extend([("Link",Cmd::Link),("Comment",Cmd::Comment),("Paragraph spacing",Cmd::Spacing),("Bullets and numbering",Cmd::List)]);}
    let labels:Vec<&str>=list.iter().map(|v|v.0).collect();if let Some(n)=dropdown::simple(hwnd,&labels,None,Some(Cmd::Tab(99))){command(hwnd,p,list[n].1);}
}}
#[cfg(test)]mod tests{use super::*;
unsafe fn window(text:&str)->(HWND,*mut State){unsafe{let h=create(null_mut(),false,None,false);let p=tabs::state(h);MoveWindow(h,0,0,1300,900,0);blank(&mut *p);load_document((*p).edit,&Document::from_text(text)).unwrap();(*p).pages.clear();ensure_pages(&mut *p);layout(h,&mut *p);pages::sync(h,&mut *p,true);(h,p)}}
unsafe fn pick(p:*mut State)->Pick{unsafe{(*p).things.pick.clone().unwrap_or_else(||panic!("nothing selected: {}",(*p).status))}}
unsafe fn screen(h:HWND,p:*mut State,x:f32,y:f32)->(i32,i32){unsafe{let k=pick(p);let q=seen(h,&*p,k.cp,&k.object).unwrap();let (x,y)=objects::turn(&k.object,x,y);let (x,y)=q.px(x,y);(x.round() as i32,y.round() as i32)}}
unsafe fn grip(h:HWND,p:*mut State,g:Grip)->(i32,i32){unsafe{let k=pick(p);let q=seen(h,&*p,k.cp,&k.object).unwrap();let v=grips(&k.object,q.k,(*p).things.crop).into_iter().find(|v|v.0==g).unwrap().1;let (x,y)=q.px(v.0,v.1);(x.round() as i32,y.round() as i32)}}
/// The keys of the real keyboard must not take part: Shift changes how sizes are dragged.
unsafe fn mouse(h:HWND,p:*mut State,a:(i32,i32),b:(i32,i32)){unsafe{let mut keys=[0u8;256];if std::env::var_os("OFFICE_TEST_SHIFT").is_some(){keys[VK_SHIFT as usize]=0x80;}SetKeyboardState(keys.as_ptr());assert!(press(h,p,a.0,a.1),"press at {a:?} took nothing");drag(h,&mut *p,(a.0+b.0)/2,(a.1+b.1)/2);drag(h,&mut *p,b.0,b.1);assert!(release(h,&mut *p,b.0,b.1));(*p).things.press=(0,-1000,0);}}
unsafe fn done(h:HWND,p:*mut State){unsafe{(*p).dirty=false;DestroyWindow(h);}}
#[test]fn objects_survive_the_text_control(){unsafe{
    let (h,p)=window("One\nTwo\nThree");let s=&mut *p;let mut all=vec![Object::new(3000,2000,Kind::Shape(Shape::named("star5"))),Object::new(6000,3400,Kind::Chart(Chart::sample("line"))),objects::diagram("cycle",&["A".into(),"B".into(),"C".into()],&charts::PALETTES[0].1)];all[0].rot=30.0;
    for (i,o) in all.iter().enumerate(){select_range(s.edit,i as i32*2,i as i32*2);insert(h,s,o.clone()).unwrap();assert_eq!(*pick(p).object,*o,"object {i}");assert_eq!(s.tab,7);}
    let d=extract(s.edit).unwrap();let found:Vec<_>=d.paragraphs.iter().flat_map(|p|&p.runs).filter_map(|r|r.style.image.as_ref()?.object.clone()).collect();assert_eq!(found.len(),3);for o in &all{assert!(found.iter().any(|f|**f==*o));}
    select_range(s.edit,0,0);pages::sync(h,s,true);assert!(s.things.pick.is_none()&&s.tab!=7);done(h,p);
}}
#[test]fn drawing_by_hand_grouping_and_lining_up(){unsafe{
    let (h,p)=window("One\nTwo\nThree");new_shape(h,p,"freehand");let c={let r=pages::sheet_place(h,&*p,0).unwrap();move |x:f32,y:f32|((r.0+x*r.2) as i32,(r.1+y*r.2) as i32)};
    let a=c(3000.0,3000.0);assert!(press(h,p,a.0,a.1));for i in 1..=40{let t=i as f32/40.0*6.2832;let q=c(4000.0-1000.0*t.cos(),3000.0-800.0*t.sin());drag(h,&mut *p,q.0,q.1);}assert!(release(h,&mut *p,a.0,a.1));
    let k=pick(p);let s=k.object.shape().unwrap();assert!(s.free.is_some()&&s.fill.on,"a closed stroke is filled");assert!((k.object.w-2000).abs()<120&&(k.object.h-1600).abs()<120,"{} {}",k.object.w,k.object.h);assert_eq!(k.object.label(),"Drawing");
    let back=docx::read_docx_reader(io::Cursor::new(docx::encode_docx(&extract((*p).edit).unwrap()).unwrap())).unwrap();let o=back.paragraphs.iter().flat_map(|p|&p.runs).find_map(|r|r.style.image.as_ref()?.object.clone()).unwrap();assert_eq!((o.w,o.h),(k.object.w,k.object.h));assert_eq!(o.shape().unwrap().free.as_ref().unwrap().2[0].len(),s.free.as_ref().unwrap().2[0].len());
    let add=|name:&str,x:i32,y:i32|{let mut o=Object::new(1200,900,Kind::Shape(Shape::named(name)));o.place=Place{wrap:FRONT,x,y,z:next_z((*p).edit),..Place::default()};select_range((*p).edit,0,0);insert(h,&mut *p,o).unwrap();pick(p).cp};
    add("rect",2000,6000);add("ellipse",5000,7000);let cp=add("star5",8200,6600);let all:Vec<i32>=floats((*p).edit).iter().map(|f|f.cp).collect();assert_eq!(all.len(),4);
    // Three of the four are chosen, spread out, grouped, and taken apart again.
    let free=floats((*p).edit).iter().find(|f|f.object.label()=="Drawing").unwrap().cp;(*p).things.more=all.iter().copied().filter(|c|*c!=cp&&*c!=free).collect();line_up(h,&mut *p,3).unwrap();line_up(h,&mut *p,6).unwrap();let now=chosen(h,&*p);assert_eq!(now.len(),3);assert!(now.iter().all(|v|(v.4-6000.0).abs()<2.0),"{:?}",now.iter().map(|v|(v.3,v.4)).collect::<Vec<_>>());assert!(now.iter().any(|v|(v.3-5100.0).abs()<3.0));
    group(h,&mut *p).unwrap();let g=pick(p);assert_eq!(g.object.label(),"Group");let Kind::Group{parts,..}=&g.object.kind else{panic!()};assert_eq!(parts.len(),3);assert_eq!((g.object.w,g.object.h),(7400,900));if let Some(dir)=std::env::var_os("OFFICE_DUMP"){fs::write(PathBuf::from(dir).join("drawing-and-group.docx"),docx::encode_docx(&extract((*p).edit).unwrap()).unwrap()).unwrap();}assert_eq!(floats((*p).edit).len(),2);
    edit(h,p,|o|o.rot=90.0);ungroup(h,&mut *p).unwrap();let v=chosen(h,&*p);assert_eq!(v.len(),3);assert!(v.iter().all(|v|v.1.rot==90.0));let xs:Vec<f32>=v.iter().map(|v|v.3).collect();assert!(xs.iter().all(|x|(x-xs[0]).abs()<3.0),"turned group stands upright {xs:?}");
    send((*p).edit,EM_UNDO,0,0);stale((*p).edit);assert_eq!(floats((*p).edit).len(),2,"one step back brings the group");done(h,p);
}}
#[test]fn words_of_a_group_change_in_place(){unsafe{
    let (h,p)=window("One");let part=|x:i32,t:&str|{let mut s=Shape::named("rect");s.text.text=t.into();s.text.bold=true;objects::Part{x,y:0,w:900,h:900,rot:0.0,fh:false,fv:false,shape:s,inner:None}};insert(h,&mut *p,Object::new(3000,900,Kind::Group{w:3000,h:900,parts:vec![part(0,"A\nB"),part(1000,""),part(2000,"C")],layout:String::new()})).unwrap();
    let words=|p:*mut State|{let k=pick(p);let Kind::Group{parts,..}=&k.object.kind else{panic!()};parts.iter().map(|p|p.shape.text.text.clone()).collect::<Vec<_>>()};let say=|t:&str|forms::WORDS.with(|w|*w.borrow_mut()=Some([vec![Some(t.to_owned())]].into()));
    say("A\u{21b5}Bee\nSea");command(h,p,Cmd::Obj(Ob::Items));assert_eq!(words(p),["A\nBee","","Sea"]);let k=pick(p);let Kind::Group{parts,..}=&k.object.kind else{panic!()};assert!(parts[0].shape.text.looks()[0].bold);say("only one");command(h,p,Cmd::Obj(Ob::Items));assert_eq!(words(p),["A\nBee","","Sea"]);assert!((*p).status.contains("2 shapes"));forms::WORDS.with(|w|*w.borrow_mut()=None);done(h,p);
}}
#[test]fn equations_in_the_editor(){unsafe{
    let (h,p)=window("One\nTwo");let e=crate::equation::Equation{text:"x=(-b+-sqrt(b^2-4a c))/(2a)".into(),size:24,color:0};select_range((*p).edit,3,3);insert(h,&mut *p,crate::equation::object(e).unwrap()).unwrap();let k=pick(p);assert_eq!(k.object.label(),"Equation");assert!(grips(&k.object,0.1,false).iter().all(|g|g.0!=Grip::Turn));
    let mut big=(*k.object).clone();big.w*=2;big.h*=2;put(h,&mut *p,k.cp,big).unwrap();let k=pick(p);assert!((47..=49).contains(&k.object.equation().unwrap().size));equation(h,p,|e|e.text="a/b".into());assert_eq!(pick(p).object.equation().unwrap().text,"a/b");equation(h,p,|e|e.text="a/(".into());{let s=&mut *p;assert!(!s.status.is_empty());}assert_eq!(pick(p).object.equation().unwrap().text,"a/b");
    let bytes=docx::encode_docx(&extract((*p).edit).unwrap()).unwrap();let mut z=zip::ZipArchive::new(io::Cursor::new(&bytes)).unwrap();let mut x=String::new();io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(),&mut x).unwrap();assert!(x.contains("<m:f>")&&!x.contains("w:drawing"));assert!(z.by_name("word/media/image1.png").is_err());
    let path=std::env::temp_dir().join(format!("office-equation-{}.docx",std::process::id()));fs::write(&path,&bytes).unwrap();let old=x.clone();let (h2,q)=window("");open_input(&mut *q,&path).unwrap();assert!(raw_units((*q).edit).unwrap().contains(&65532));select_range((*q).edit,0,0);send((*q).edit,0xc2,1,wide("New ").as_ptr() as isize);let after=docx_output(&mut *q).unwrap().0;let mut z=zip::ZipArchive::new(io::Cursor::new(after)).unwrap();let mut x=String::new();io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(),&mut x).unwrap();let m=|t:&str|t[t.find("<m:oMath").unwrap()..t.find("</m:oMath>").unwrap()].to_owned();assert_eq!(m(&x),m(&old),"an untouched equation stays as it was");
    let at=raw_units((*q).edit).unwrap().iter().position(|u|*u==65532).unwrap() as i32;select_range((*q).edit,at,at+1);stale((*q).edit);(*q).things.seen=None;refresh(h2,&mut *q);equation(h2,q,|e|e.text="sqrt(y)".into());let after=docx_output(&mut *q).unwrap().0;let mut z=zip::ZipArchive::new(io::Cursor::new(after)).unwrap();let mut x=String::new();io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(),&mut x).unwrap();assert_eq!(x.matches("<m:oMath ").count(),1);assert!(x.contains("<m:rad>")&&!x.contains("<m:f>"));
    let _=fs::remove_file(path);done(h2,q);done(h,p);
}}
#[test]fn drawing_moving_sizing_turning(){unsafe{
    let (h,p)=window(&"Some words on the page.\n".repeat(20));let s=&mut *p;let (_,l,t,k)=pages::sheet_under(h,s,600,400).unwrap();let at=|x:f32,y:f32|((l+x*k).round() as i32,(t+y*k).round() as i32);
    new_shape(h,p,"rightArrow");mouse(h,p,at(3000.0,3000.0),at(6000.0,4500.0));let o=pick(p).object;assert!(o.floats()&&(o.w-3000).abs()<40&&(o.h-1500).abs()<40&&(o.place.x-3000).abs()<40&&(o.place.y-3000).abs()<40,"{o:?}");assert!(s.things.draw.is_none());
    let text=extract(s.edit).unwrap().plain();
    // Bottom right handle: the top left corner stays.
    let g=grip(h,p,Grip::Size(4));mouse(h,p,g,(g.0+100,g.1+50));let n=pick(p).object;assert!((n.w-o.w-(100.0/k) as i32).abs()<40&&(n.h-o.h-(50.0/k) as i32).abs()<40);assert!((n.place.x-o.place.x).abs()<30&&(n.place.y-o.place.y).abs()<30);
    let g=grip(h,p,Grip::Size(0));mouse(h,p,g,(g.0+40,g.1+20));let m=pick(p).object;assert!(m.w<n.w&&m.place.x>n.place.x&&(m.place.x+m.w-n.place.x-n.w).abs()<30);
    // Turn a quarter, then size it: the opposite edge stays in place.
    let c=screen(h,p,m.w as f32/2.0,m.h as f32/2.0);let g=grip(h,p,Grip::Turn);mouse(h,p,g,(c.0+200,c.1));assert_eq!(pick(p).object.rot,90.0);let far=screen(h,p,0.0,m.h as f32/2.0);let g=grip(h,p,Grip::Size(3));mouse(h,p,g,(g.0,g.1+60));let q=pick(p).object;assert!(q.w>m.w&&q.h==m.h);let now=screen(h,p,0.0,m.h as f32/2.0);assert!((far.0-now.0).abs()<3&&(far.1-now.1).abs()<3,"{far:?} {now:?}");
    let g=grip(h,p,Grip::Adjust(0));mouse(h,p,g,(g.0+12,g.1+8));assert_ne!(pick(p).object.shape().unwrap().adj,q.shape().unwrap().adj);
    let before=pick(p).object;let c=screen(h,p,before.w as f32/2.0,before.h as f32/2.0);mouse(h,p,c,(c.0+80,c.1+90));let after=pick(p).object;assert!((after.place.x-before.place.x-(80.0/k) as i32).abs()<30&&(after.place.y-before.place.y-(90.0/k) as i32).abs()<30);
    // Every step can be undone; the text never changed.
    assert_eq!(extract(s.edit).unwrap().plain(),text);command(h,p,Cmd::Undo);assert_eq!(*floats(s.edit)[0].object,*before);command(h,p,Cmd::Redo);assert_eq!(*floats(s.edit)[0].object,*after);
    for _ in 0..7{command(h,p,Cmd::Undo);}assert!(floats(s.edit).is_empty());assert!(!extract(s.edit).unwrap().plain().contains('\u{fffc}'));done(h,p);
}}
#[test]fn an_object_in_the_text_is_picked_and_moved(){unsafe{
    let (h,p)=window(&"Some words on the page that flow around it. ".repeat(40));let s=&mut *p;let (_,l,t,k)=pages::sheet_under(h,s,600,400).unwrap();let at=|x:f32,y:f32|((l+x*k).round() as i32,(t+y*k).round() as i32);
    let mut o=Object::new(2400,1500,Kind::Shape(Shape::named("rect")));o.place=Place{wrap:objects::AROUND,x:4000,y:2500,z:1024,..Place::default()};select_range(s.edit,0,0);insert(h,s,o).unwrap();select_range(s.edit,30,30);refresh(h,s);assert!(s.things.pick.is_none());
    let c=at(5000.0,3200.0);mouse(h,p,c,(c.0+60,c.1+40));let o=pick(p).object;assert_eq!(o.place.wrap,objects::AROUND);assert!((o.place.x as f32-4000.0-60.0/k).abs()<40.0&&(o.place.y as f32-2500.0-40.0/k).abs()<40.0,"{:?}",o.place);
    (*p).dirty=false;DestroyWindow(h);
}}
#[test]fn changing_what_is_selected(){unsafe{
    let (h,p)=window("Intro\nMore");let s=&mut *p;select_range(s.edit,5,5);insert(h,s,Object::new(2400,1500,Kind::Shape(Shape::named("rect")))).unwrap();
    begin_text(h,s,None);assert!(!s.things.text.edit.is_null());SetWindowTextW(s.things.text.edit,wide("Hello\r\nshape").as_ptr());end_text(h,s,true);assert_eq!(pick(p).object.shape().unwrap().text.text,"Hello\nshape");
    command(h,p,Cmd::Bold);assert!(pick(p).object.shape().unwrap().text.bold);command(h,p,Cmd::Obj(Ob::Shadow));assert!(pick(p).object.shape().unwrap().shadow);
    for n in 0..LOOKS{let mut q=Shape::named("rect");look(&mut q,n);assert!(q.line.on);}
    // Copy and paste keep a real object.
    let had=pick(p).object;command(h,p,Cmd::Copy);if COPIED.with(|c|c.borrow().is_some()){let at=text_units(s.edit).unwrap().len() as i32;select_range(s.edit,at,at);pages::sync(h,s,true);command(h,p,Cmd::PasteText);let d=extract(s.edit).unwrap();let v:Vec<_>=d.paragraphs.iter().flat_map(|p|&p.runs).filter_map(|r|r.style.image.as_ref()?.object.clone()).collect();assert_eq!(v.len(),2,"{}",s.status);assert!(v.iter().all(|o|**o==*had));command(h,p,Cmd::Undo);select_range(s.edit,5,6);pages::sync(h,s,true);}
    command(h,p,Cmd::Obj(Ob::Delete));assert_eq!(extract(s.edit).unwrap().plain(),"Intro\nMore");command(h,p,Cmd::Undo);select_range(s.edit,5,6);pages::sync(h,s,true);assert_eq!(*pick(p).object,*had);
    // Save, reopen, change, save again.
    let (b,_)=docx_output(s).unwrap();let file=std::env::temp_dir().join(format!("office-object-{}.docx",std::process::id()));fs::write(&file,&b).unwrap();open_input(s,&file).unwrap();select_range(s.edit,5,6);pages::sync(h,s,true);assert_eq!(pick(p).object.shape().unwrap().text.text,"Hello\nshape");
    edit(h,p,|o|{o.shape_mut().unwrap().fill.color=0x112233;o.w=4000;});let (b,_)=docx_output(s).unwrap();fs::write(&file,&b).unwrap();let d=docx::read_docx(&file).unwrap();let o=d.paragraphs[0].runs.iter().find_map(|r|r.style.image.as_ref()?.object.clone()).unwrap();assert_eq!((o.w,o.shape().unwrap().fill.color),(4000,0x112233));fs::remove_file(file).unwrap();done(h,p);
}}
/// A box is written into at once, in place, with looks for single words, and grows with them.
#[test]fn text_boxes_are_written_in_place(){unsafe{
    let (h,p)=window("First line\nSecond line");let s=&mut *p;SetWindowPos(h,HWND_BOTTOM,0,0,1300,900,SWP_NOACTIVATE|SWP_NOMOVE);layout(h,s);select_range(s.edit,3,3);pages::sync(h,s,true);let plain=extract(s.edit).unwrap().plain();
    add_box(h,p,0);let e=text_edit(s).expect("ready to type");let before=pick(p).object.h;assert_eq!(s.tab,0,"the tools for words are in reach");let v=seen(h,s,s.things.pick.as_ref().unwrap().cp,&pick(p).object).unwrap();assert!(v.y>s.setup.top as f32+200.0,"below the line with the cursor");
    SetKeyboardState([0u8;256].as_ptr());let write=|t:&str|{for c in t.encode_utf16(){SendMessageW(e,WM_CHAR,c as usize,0);}};write("Plain ");command(h,p,Cmd::Bold);assert_eq!(text_edit(s),Some(e),"a command of the ribbon does not end the writing");write("strong");command(h,p,Cmd::Bold);command(h,p,Cmd::Underline);write(" under");command(h,p,Cmd::Underline);SendMessageW(e,WM_KEYDOWN,VK_RETURN as usize,0);command(h,p,Cmd::Center);write(&"many words that need more room ".repeat(12));
    let now=live(s,s.things.text.cp).unwrap().h;assert!(now>before,"{before} {now}");let mut r:RECT=std::mem::zeroed();GetClientRect(e,&mut r);assert!(r.bottom as f32>=crate::box_text::height(&words(e,&s.things.text.start),(pick(p).object.w-288) as f32)*v.k-2.0);
    end_text(h,s,true);let o=pick(p).object;let t=&o.shape().unwrap().text;assert_eq!(o.h,now);assert!(t.text.starts_with("Plain strong under\nmany words"),"{:?}",t.text);let l=t.looks();assert_eq!(l.iter().map(|l|(l.len,l.bold,l.underline)).take(3).collect::<Vec<_>>(),[(6,false,false),(6,true,false),(7,false,true)]);assert_eq!((t.align_of(0),t.align_of(1)),(0,1));
    // Opening it and leaving again is no change.
    let version=s.things.version;open_text(h,s,None);end_text(h,s,true);assert_eq!(s.things.version,version);assert_eq!(*pick(p).object,*o);
    // One click in the box puts the cursor where it was clicked; the edge only selects.
    s.tab=0;select_range(s.edit,0,0);pages::sync(h,s,false);assert!(s.things.pick.is_none());let (x,y)=screen_of(h,s,&o,600.0,170.0);assert!(press(h,p,x,y));release(h,s,x,y);let e=text_edit(s).expect("one click is enough");let c=selection(e);assert!(c.min==c.max&&c.min>0&&c.min<18,"{}",c.min);end_text(h,s,true);
    select_range(s.edit,0,0);pages::sync(h,s,false);s.things.press=(0,-900,0);let (x,y)=screen_of(h,s,&o,900.0,0.0);assert!(press(h,p,x,y));release(h,s,x,y);assert!(text_edit(s).is_none()&&s.things.pick.is_some());
    // List entries, then the file.
    open_text(h,s,None);let e=text_edit(s).unwrap();select_range(e,0,0);command(h,p,Cmd::List);assert!(words(e,&s.things.text.start).text.starts_with(BULLET));command(h,p,Cmd::List);assert!(words(e,&s.things.text.start).text.starts_with("Plain"));command(h,p,Cmd::List);
    // Enter goes on with the list and ends it again, Backspace takes a mark away.
    let was=words(e,&s.things.text.start).text;let end=text_units(e).unwrap().len() as i32;select_range(e,end,end);let key=|k:u16|{SetKeyboardState([0u8;256].as_ptr());SendMessageW(e,WM_KEYDOWN,k as usize,0);};
    select_range(e,2,2);key(VK_RETURN);assert!(words(e,&s.things.text.start).text.starts_with(&format!("{BULLET}\n{BULLET}Plain")),"{:?}",words(e,&s.things.text.start).text);key(VK_BACK);assert!(words(e,&s.things.text.start).text.starts_with(&format!("{BULLET}\nPlain")));select_range(e,2,3);send(e,0xc2,1,wide("").as_ptr() as isize);assert_eq!(words(e,&s.things.text.start).text,was);
    end_text(h,s,true);let o=pick(p).object;
    let (b,_)=docx_output(s).unwrap();let d=docx::preserve::open(&b).unwrap().document;let mut got=d.paragraphs.iter().flat_map(|p|&p.runs).find_map(|r|r.style.image.as_ref()?.object.clone()).map(|o|(*o).clone()).unwrap();if let Some(q)=got.shape_mut(){q.text.raw.clear();}assert_eq!(got.shape().unwrap().text,o.shape().unwrap().text);assert_eq!(got.h,o.h);
    command(h,p,Cmd::Obj(Ob::Delete));assert_eq!(extract(s.edit).unwrap().plain(),plain);
    // Every ready-made box can be put in, also in line with the text.
    let all=std::env::var_os("OFFICE_EVERYTHING").map(PathBuf::from);for n in (0..BOXES.len()).chain([13]){add_box(h,p,n);assert!(text_edit(s).is_some(),"{n}");let e=text_edit(s).unwrap();let r=selection(e);let len=text_units(e).unwrap().len() as i32;assert!(r.min==0&&r.max>=len,"the sample words are replaced by typing");end_text(h,s,true);assert_eq!(pick(p).object.floats(),n!=13);let to=if n==13{0}else{s.things.pick.as_ref().unwrap().cp+1};select_range(s.edit,to,to);pages::sync(h,s,true);}
    let (b,_)=docx_output(s).unwrap();if let Some(d)=all{fs::create_dir_all(&d).unwrap();fs::write(d.join("text-boxes.docx"),b).unwrap();}
    // Drawing one with the mouse starts the writing as well.
    add_box(h,p,12);let (l,t,k)=pages::sheet_place(h,s,0).unwrap();let y=(content_top(s)+200) as f32;let _=t;let at=|x:f32,d:f32|((l+x*k) as i32,(y+d) as i32);let (a,b)=(at(2000.0,0.0),at(6000.0,90.0));assert!(press(h,p,a.0,a.1));drag(h,s,b.0,b.1);release(h,s,b.0,b.1);assert!(text_edit(s).is_some());assert!((pick(p).object.w-4000).abs()<60);end_text(h,s,true);done(h,p);
}}
/// The same at the very end of a document, and in an empty one.
/// No word may slip out of sight while writing, whatever the design or zoom.
#[test]fn all_words_are_seen_while_writing(){unsafe{
    let (h,p)=window("Notes\n\n");let s=&mut *p;SetWindowPos(h,HWND_BOTTOM,0,0,1366,800,SWP_NOACTIVATE|SWP_NOMOVE);layout(h,s);
    for zoom in [70,100,130]{s.zoom=zoom;layout(h,s);for n in 0..12{let len=text_units(s.edit).unwrap().len() as i32;select_range(s.edit,len,len);pages::sync(h,s,true);add_box(h,p,n);let e=text_edit(s).expect("open");let t=words(e,&s.things.text.start);let k=pages::sheet_under(h,s,600,400).unwrap().3;let mut r:RECT=std::mem::zeroed();GetClientRect(e,&mut r);let b=bottom_of(e,&t,k);assert!(b<=r.bottom as f32+4.0,"design {n} at {zoom} %: words end at {b}, the field at {}",r.bottom);end_text(h,s,true);assert_eq!(pick(p).object.h,pick(p).object.h.max(crate::box_text::needed(&pick(p).object)));}}
    done(h,p);
}}
#[test]fn a_text_box_at_the_end(){unsafe{
    for text in ["","Notes\n\n","Notes"]{let (h,p)=window(text);let s=&mut *p;SetWindowPos(h,HWND_BOTTOM,0,0,1366,800,SWP_NOACTIVATE|SWP_NOMOVE);layout(h,s);let n=text_units(s.edit).unwrap().len() as i32;select_range(s.edit,n,n);pages::sync(h,s,true);
        s.view.changing+=1;add_box(h,p,5);s.view.changing-=1;pages::sync(h,s,true);let r=selection(s.edit);assert!(text_edit(s).is_some(),"{text:?} {} {} {}",r.min,r.max,s.things.pick.is_some());end_text(h,s,true);done(h,p);}
}}
unsafe fn screen_of(h:HWND,s:&State,o:&Object,x:f32,y:f32)->(i32,i32){unsafe{let f=floats(s.edit);let q=seen(h,s,f[0].cp,o).unwrap();let (x,y)=q.px(x,y);(x.round() as i32,y.round() as i32)}}
#[test]fn chart_data_sheet(){
    let c=Chart::sample("column");let v=grid(&c);let mut n=c.clone();from_grid(&mut n,v.clone()).unwrap();assert_eq!(n,c);let mut w=v.clone();w.push(vec!["New".into(),"1,250.5".into(),"".into(),"3".into()]);from_grid(&mut n,w).unwrap();assert_eq!(n.cats.last().unwrap(),"New");assert_eq!(n.series[0].vals.last().unwrap(),&Some(1250.5));assert_eq!(n.series[1].vals.last().unwrap(),&None);
    let mut w=v.clone();w[1][1]="many".into();assert!(from_grid(&mut n,w).unwrap_err().to_string().contains("many"));for k in charts::FAMILIES.iter().flat_map(|f|f.kinds){let c=Chart::sample(k.0);let mut n=c.clone();from_grid(&mut n,grid(&c)).unwrap();assert_eq!(n,c,"{}",k.0);}
}
#[test]fn sizes(){assert_eq!(size_value("2.54 cm"),Some(1440));assert_eq!(size_value("1in"),Some(1440));assert_eq!(size_value("72pt"),Some(1440));assert_eq!(size_value("25,4 mm"),Some(1440));assert_eq!(size_value("x"),None);}
/// One of everything through the real control into files for the format checker.
#[test]fn one_of_everything(){unsafe{
    let (h,p)=window("");let s=&mut *p;let dir=std::env::var_os("OFFICE_EVERYTHING").map(PathBuf::from);let shapes:Vec<Object>=shapes::GROUPS.iter().flat_map(|g|g.shapes).enumerate().map(|(i,n)|{let mut q=Shape::named(n.0);look(&mut q,(i%24) as u8);if !shapes::connector(&q.preset){q.text.text=format!("{i}");}Object::new(1500,1100,Kind::Shape(q))}).collect();
    let charts:Vec<Object>=charts::FAMILIES.iter().flat_map(|f|f.kinds).enumerate().map(|(i,k)|{let mut c=Chart::sample(k.0);c.look=(i%4) as u8;c.labels=i%3==0;Object::new(7000,3800,Kind::Chart(c))}).collect();let names:Vec<String>=["Plan","Build","Test","Ship"].iter().map(|s|s.to_string()).collect();let diagrams:Vec<Object>=objects::DIAGRAMS.iter().map(|d|{let mut o=objects::diagram(d.0,&names,&charts::PALETTES[0].1);fit(&mut o,8000);o}).collect();
    for (name,list) in [("boxes",(0..BOXES.len()).map(objects::text_box).collect()),("shapes",shapes),("charts",charts),("diagrams",diagrams)]{let mut d=Document::default();let mut q=Paragraph::default();for o in &list{q.runs.push(Run{text:"\u{fffc}".into(),style:Style{image:Some(objects::image(o.clone()).unwrap()),..Style::default()}});}d.paragraphs.push(q);load_document(s.edit,&d).unwrap();let e=extract(s.edit).unwrap();let same=|d:&Document|d.paragraphs.iter().flat_map(|p|&p.runs).filter_map(|r|r.style.image.as_ref()?.object.clone()).map(|o|(*o).clone()).collect::<Vec<_>>();assert_eq!(same(&e),list,"{name}");let b=docx::encode_docx(&e).unwrap();if let Some(dir)=&dir{fs::create_dir_all(dir).unwrap();fs::write(dir.join(format!("{name}.docx")),&b).unwrap();}}
    done(h,p);
}}
/// Real windows with something selected, kept as pictures. OFFICE_OBJECT_SHOTS=<dir>
#[test]fn selected_things_look_right(){unsafe{
    let Some(dir)=std::env::var_os("OFFICE_OBJECT_SHOTS") else{return};let dir=PathBuf::from(dir);fs::create_dir_all(&dir).unwrap();
    let shot=|h:HWND,name:&str|{let mut m:MSG=std::mem::zeroed();for _ in 0..12{while PeekMessageW(&mut m,null_mut(),0,0,PM_REMOVE)!=0{TranslateMessage(&m);DispatchMessageW(&m);}InvalidateRect(h,null(),0);UpdateWindow(h);std::thread::sleep(std::time::Duration::from_millis(12));}
        let mut r:RECT=std::mem::zeroed();GetWindowRect(h,&mut r);let (w,hh)=(r.right-r.left,r.bottom-r.top);let dc=GetDC(null_mut());let mem=CreateCompatibleDC(dc);let mut bits:*mut c_void=null_mut();let bmp=CreateDIBSection(mem,&bitmap_info(w,hh),DIB_RGB_COLORS,&mut bits,null_mut(),0);let old=SelectObject(mem,bmp);windows_sys::Win32::Storage::Xps::PrintWindow(h,mem,2);GdiFlush();
        let img=crate::pdf_export::PageImage{width:w as u32,height:hh as u32,bgra:std::slice::from_raw_parts(bits as *const u8,(w*hh*4) as usize).to_vec()};SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);ReleaseDC(null_mut(),dc);fs::write(dir.join(format!("{name}.png")),file_menu::png(&img).unwrap()).unwrap();};
    let dark=std::env::var_os("OFFICE_DARK_PREVIEW").is_some();let h=create(null_mut(),dark,None,false);let p=tabs::state(h);let s=&mut *p;SetWindowPos(h,HWND_BOTTOM,-4000,40,1500,1000,SWP_NOACTIVATE);ShowWindow(h,SW_SHOWNA);shot(h,"start");std::thread::sleep(std::time::Duration::from_millis(300));
    let mut d=Document::from_text(&format!("Quarterly review\n{}\nSales by region\n\nNotes after the table.\n{}","The first quarter closed ahead of plan. Orders grew in every region, and the new service line reached its target two weeks early. ".repeat(3),"More text follows here so the page looks like a real one. ".repeat(6)));d.paragraphs[0].heading=1;d.paragraphs[0].runs[0].style.size=40;
    let mut t=Table::blank(4,4,3,9000);for (r,v) in [["Region","2025","2026"],["North","120","150"],["South","90","130"],["East","60","95"]].iter().enumerate(){for (c,x) in v.iter().enumerate(){t.rows[r].cells[c].paragraphs=Document::from_text(x).paragraphs;t.rows[r].cells[c].look.fill=if r==0{Some(0xd9e5f7)}else if r==2{Some(0xf4f6fa)}else{None};}}d.tables.push(t);
    load_document(s.edit,&d).unwrap();s.pages.clear();ensure_pages(s);layout(h,s);count(s);pages::sync(h,s,true);
    let raw=raw_units(s.edit).unwrap();let row=raw.iter().position(|u|*u==65529).unwrap() as i32;select_range(s.edit,row+2,row+2);pages::sync(h,s,false);s.tab=8;shot(h,"table");
    select_range(s.edit,0,0);let mut q=Shape::named("rightArrow");look(&mut q,13);q.text.text="Next step".into();let mut o=Object::new(3000,1500,Kind::Shape(q));o.rot=15.0;o.place=Place{wrap:FRONT,x:7600,y:1700,z:2048,..Place::default()};insert(h,s,o).unwrap();shot(h,"shape");
    let mut q=Shape::named("cloud");look(&mut q,8);let mut o=Object::new(3600,2400,Kind::Shape(q));o.place=Place{wrap:BEHIND,x:1500,y:1900,z:1024,..Place::default()};select_range(s.edit,1,1);insert(h,s,o).unwrap();shot(h,"behind");
    begin_text(h,s,None);SetWindowTextW(s.things.text.edit,wide("Typing here").as_ptr());shot(h,"typing");end_text(h,s,true);
    let end=raw_units(s.edit).unwrap().iter().rposition(|u|*u==65531).unwrap() as i32+2;select_range(s.edit,end,end);let c=from_table("column",&d.tables[0]).unwrap();assert_eq!((c.cats.len(),c.series[0].name.as_str()),(3,"2025"));insert(h,s,Object::new(7600,4200,Kind::Chart(c))).unwrap();shot(h,"chart");
    command(h,p,Cmd::Undo);select_range(s.edit,end,end);insert(h,s,{let mut o=objects::diagram("chevrons",&["Plan".into(),"Build".into(),"Ship".into()],&charts::PALETTES[0].1);fit(&mut o,8000);o}).unwrap();shot(h,"diagram");
    command(h,p,Cmd::Undo);select_range(s.edit,end,end);let png={let mut c=Object::new(4000,2600,Kind::Chart(Chart::sample("area")));c.alt="x".into();objects::pixels(&c,0.12).unwrap().png(false).unwrap()};let mut o=picture_object(&docx::Image::new(png,6000).unwrap());if let Kind::Picture(q)=&mut o.kind{q.shape="ellipse".into();q.line.on=true;q.line.color=0x2f6fd0;q.line.width=12;}insert(h,s,o).unwrap();s.things.crop=true;shot(h,"picture");
    MoveWindow(h,-4000,40,900,800,1);layout(h,s);shot(h,"narrow");s.dirty=false;DestroyWindow(h);
}}
/// Answer the next dialog from another thread: fill its first field, keep a picture, press Enter.
fn answer(text:Option<&'static str>,name:&'static str)->std::thread::JoinHandle<bool>{std::thread::spawn(move||unsafe{
    for _ in 0..300{std::thread::sleep(std::time::Duration::from_millis(20));let mut h:HWND=null_mut();loop{h=FindWindowExW(null_mut(),h,wide("RustOfficeForm").as_ptr(),null());if h.is_null(){break;}let mut id=0;GetWindowThreadProcessId(h,&mut id);if id==std::process::id(){break;}}if h.is_null(){continue;}
        std::thread::sleep(std::time::Duration::from_millis(250));let e=FindWindowExW(h,null_mut(),wide("EDIT").as_ptr(),null());if let Some(t)=text{let v=wide(t);SendMessageW(e,WM_SETTEXT,0,v.as_ptr() as isize);}
        if let Some(dir)=std::env::var_os("OFFICE_OBJECT_SHOTS"){std::thread::sleep(std::time::Duration::from_millis(150));let mut r:RECT=std::mem::zeroed();GetWindowRect(h,&mut r);let (w,hh)=(r.right-r.left,r.bottom-r.top);let dc=GetDC(null_mut());let mem=CreateCompatibleDC(dc);let mut bits:*mut c_void=null_mut();let bmp=CreateDIBSection(mem,&bitmap_info(w,hh),DIB_RGB_COLORS,&mut bits,null_mut(),0);let old=SelectObject(mem,bmp);windows_sys::Win32::Storage::Xps::PrintWindow(h,mem,2);GdiFlush();let img=crate::pdf_export::PageImage{width:w as u32,height:hh as u32,bgra:std::slice::from_raw_parts(bits as *const u8,(w*hh*4) as usize).to_vec()};SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);ReleaseDC(null_mut(),dc);let dir=PathBuf::from(dir);let _=fs::create_dir_all(&dir);fs::write(dir.join(format!("{name}.png")),file_menu::png(&img).unwrap()).unwrap();}
        PostMessageW(e,WM_KEYDOWN,VK_RETURN as usize,0);std::thread::sleep(std::time::Duration::from_millis(200));if IsWindow(h)!=0{PostMessageW(h,WM_CLOSE,0,0);return false;}return true;}false
})}
#[test]fn dialogs_change_the_object(){unsafe{
    let (h,p)=window("Text");let s=&mut *p;SetWindowPos(h,HWND_BOTTOM,-4000,40,1300,900,SWP_NOACTIVATE);insert(h,s,Object::new(7000,4000,Kind::Chart(Chart::sample("line")))).unwrap();
    let t=answer(Some("5 cm"),"dialog-size");command(h,p,Cmd::Obj(Ob::Size));assert!(t.join().unwrap());assert_eq!(pick(p).object.w,2835);
    let t=answer(Some("Sales"),"dialog-titles");command(h,p,Cmd::Obj(Ob::Parts));assert!(t.join().unwrap());assert_eq!(pick(p).object.chart().unwrap().title,"Sales");
    let before=pick(p).object;let t=answer(None,"dialog-data");command(h,p,Cmd::Obj(Ob::Data));let _=t.join().unwrap();assert_eq!(pick(p).object.chart().unwrap().series,before.chart().unwrap().series);
    done(h,p);
}}
/// The same through window messages, as a mouse and keyboard send them.
#[test]fn mouse_and_keyboard_messages(){unsafe{
    let (h,p)=window(&"Some words on the page.\n".repeat(12));let s=&mut *p;SetWindowPos(h,HWND_BOTTOM,-4000,40,1300,900,SWP_NOACTIVATE);ShowWindow(h,SW_SHOWNA);let (_,l,t,k)=pages::sheet_under(h,s,600,400).unwrap();let at=|x:f32,y:f32|((l+x*k) as i32,(t+y*k) as i32);
    // Messages go to whichever window is at the point; a drag then belongs to the main window.
    let down=|q:(i32,i32)|{let mut v=POINT{x:q.0,y:q.1};MapWindowPoints(h,(*p).edit,&mut v,1);let mut r:RECT=std::mem::zeroed();GetClientRect((*p).edit,&mut r);let (w,v)=if v.x>=0&&v.y>=0&&v.x<r.right&&v.y<r.bottom{((*p).edit,v)}else{(h,POINT{x:q.0,y:q.1})};SendMessageW(w,WM_LBUTTONDOWN,1,(v.y<<16|v.x&0xffff) as isize);};
    let point=|m:u32,q:(i32,i32)|{let w=if GetCapture()==(*p).edit{(*p).edit}else{h};let mut v=POINT{x:q.0,y:q.1};MapWindowPoints(h,w,&mut v,1);SendMessageW(w,m,if m==WM_LBUTTONUP{0}else{1},(v.y<<16|v.x&0xffff) as isize);};let stroke=|a:(i32,i32),b:(i32,i32)|{down(a);point(WM_MOUSEMOVE,((a.0+b.0)/2,(a.1+b.1)/2));point(WM_MOUSEMOVE,b);point(WM_LBUTTONUP,b);(*p).things.press=(0,-900,0);};
    new_shape(h,p,"ellipse");stroke(at(3000.0,2500.0),at(5000.0,4000.0));let o=pick(p).object;assert!((o.w-2000).abs()<60&&(o.h-1500).abs()<60);let c=at(4000.0,3300.0);stroke(c,(c.0+60,c.1+40));assert!(pick(p).object.place.x>o.place.x+500);
    // Clicking the text lets go of it, clicking it selects it again.
    stroke(at(1600.0,1600.0),at(1600.0,1600.0));assert!(s.things.pick.is_none(),"{:?}",{let r=selection(s.edit);(r.min,r.max)});assert_ne!(s.tab,7);let o=floats(s.edit)[0].object.clone();let c=at(o.place.x as f32+1000.0,o.place.y as f32+700.0);stroke(c,c);assert!(s.things.pick.is_some());
    // The arrow keys nudge it, Delete removes it, typing after that edits the text again.
    let key=|k:u16|{SendMessageW((*p).edit,WM_KEYDOWN,k as usize,0);};key(VK_RIGHT);assert_eq!(pick(p).object.place.x-o.place.x,120);key(VK_DELETE);assert!(floats(s.edit).is_empty());let r=selection(s.edit);assert!(s.things.pick.is_none()&&r.min==r.max,"{} {} {}",s.things.pick.is_some(),r.min,r.max);let n=text_units(s.edit).unwrap().len();SendMessageW(s.edit,WM_CHAR,'x' as usize,0);assert_eq!(text_units(s.edit).unwrap().len(),n+1);
    // Typing with a shape selected writes into the shape.
    new_shape(h,p,"rect");stroke(at(3000.0,2500.0),at(5000.0,4000.0));SendMessageW(s.edit,WM_CHAR,'H' as usize,0);assert!(!s.things.text.edit.is_null());SendMessageW(s.edit,WM_CHAR,'i' as usize,0);stroke(at(1600.0,1600.0),at(1600.0,1600.0));assert_eq!(floats(s.edit)[0].object.shape().unwrap().text.text,"Hi");
    // Every free object is on the printed page, in preview, and in the PDF; those behind the text under it.
    let ink=|s:&mut State|{let dc=GetDC(null_mut());let v=complete_pages(s.edit,dc,s.setup).unwrap();let i=rendered_page(s.edit,dc,s.setup,&v[..1],&s.parts,1,1).unwrap();let j=recorded_page(s.edit,dc,s.setup,&v[..1],&s.parts,1,1).unwrap().image(dc,816,1056).unwrap();ReleaseDC(null_mut(),dc);[i,j].map(|i|{let (x,y)=(4000*i.width as usize/s.setup.width as usize,3700*i.height as usize/s.setup.height as usize);let q=(y*i.width as usize+x)*4;(i.bgra[q+2],i.bgra[q+1],i.bgra[q])})};
    let c=at(4000.0,3300.0);stroke(c,c);edit(h,p,|o|{let q=o.shape_mut().unwrap();q.text.text.clear();q.fill=Fill{on:true,color:0xcc2200,to:None,angle:90,clear:0};});for v in ink(s){assert!(v.0>190&&v.1<50&&v.2<20,"{v:?}");}
    let pdf=std::env::temp_dir().join(format!("office-shape-{}.pdf",std::process::id()));export_pdf(s.edit,s.setup,&s.parts,&pdf).unwrap();fs::remove_file(pdf).unwrap();done(h,p);
}}
}

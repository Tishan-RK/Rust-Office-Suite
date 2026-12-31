//! What screen readers need from the text control: its words, their looks, the cursor and
//! where everything stands, through Windows' UI Automation. All calls arrive on the thread
//! of the window.
use crate::text_control::{Core,core};
use std::{cell::Cell,ffi::c_void,ptr::null_mut};
use windows_sys::{core::{BSTR,GUID,HRESULT},Win32::{Foundation::*,Graphics::Gdi::*,System::{Com::SAFEARRAY,Ole::*,Variant::*},UI::{Accessibility::*,Input::KeyboardAndMouse::GetFocus,WindowsAndMessaging::*}}};
type P=*mut c_void;
const GONE:HRESULT=0x80040201u32 as i32;const NONE:HRESULT=0x80004002u32 as i32;const BAD:HRESULT=0x80070057u32 as i32;const NOT:HRESULT=0x80004001u32 as i32;
const UNKNOWN:u128=0x00000000_0000_0000_C000_000000000046;const SIMPLE:u128=0xd6dd68d1_86fd_4332_8666_9abedea2d24c;const TEXT:u128=0x3589c92c_63f3_4367_99bb_ada653b77cf2;const RANGE:u128=0x5347ad7b_c355_46f8_aff5_909033582f63;
fn same(a:*const GUID,b:u128)->bool{let g=GUID::from_u128(b);unsafe{let a=&*a;(a.data1,a.data2,a.data3,a.data4)==(g.data1,g.data2,g.data3,g.data4)}}
#[repr(C)]#[derive(Clone,Copy)]pub struct Var{vt:u16,r:[u16;3],v:u64,w:u64}
impl Var{const EMPTY:Self=Self{vt:0,r:[0;3],v:0,w:0};fn int(v:i32)->Self{Self{vt:VT_I4,v:v as u32 as u64,..Self::EMPTY}}fn yes(v:bool)->Self{Self{vt:VT_BOOL,v:if v{0xffff}else{0},..Self::EMPTY}}fn real(v:f64)->Self{Self{vt:VT_R8,v:v.to_bits(),..Self::EMPTY}}fn text(s:&str)->Self{Self{vt:VT_BSTR,v:bstr(&s.encode_utf16().collect::<Vec<_>>()) as u64,..Self::EMPTY}}fn object(p:P)->Self{Self{vt:VT_UNKNOWN,v:p as u64,..Self::EMPTY}}}
fn bstr(v:&[u16])->BSTR{unsafe{SysAllocStringLen(v.as_ptr(),v.len() as u32)}}
unsafe fn array(vt:VARENUM,n:usize,mut each:impl FnMut(usize)->*const c_void)->*mut SAFEARRAY{unsafe{let a=SafeArrayCreateVector(vt,0,n as u32);if !a.is_null(){for i in 0..n{let k=i as i32;SafeArrayPutElement(a,&k,each(i));}}a}}

// ---- the control
#[repr(C)]struct SimpleTable{ask:unsafe extern "system" fn(P,*const GUID,*mut P)->HRESULT,add:unsafe extern "system" fn(P)->u32,less:unsafe extern "system" fn(P)->u32,options:unsafe extern "system" fn(P,*mut i32)->HRESULT,pattern:unsafe extern "system" fn(P,i32,*mut P)->HRESULT,value:unsafe extern "system" fn(P,i32,*mut Var)->HRESULT,host:unsafe extern "system" fn(P,*mut P)->HRESULT}
#[repr(C)]struct TextTable{ask:unsafe extern "system" fn(P,*const GUID,*mut P)->HRESULT,add:unsafe extern "system" fn(P)->u32,less:unsafe extern "system" fn(P)->u32,selection:unsafe extern "system" fn(P,*mut *mut SAFEARRAY)->HRESULT,visible:unsafe extern "system" fn(P,*mut *mut SAFEARRAY)->HRESULT,child:unsafe extern "system" fn(P,P,*mut P)->HRESULT,point:unsafe extern "system" fn(P,UiaPoint,*mut P)->HRESULT,all:unsafe extern "system" fn(P,*mut P)->HRESULT,kind:unsafe extern "system" fn(P,*mut i32)->HRESULT}
#[repr(C)]struct Element{simple:&'static SimpleTable,text:&'static TextTable,count:Cell<u32>,window:HWND}
static SIMPLE_TABLE:SimpleTable=SimpleTable{ask:ask_simple,add:add_simple,less:less_simple,options,pattern,value,host};
static TEXT_TABLE:TextTable=TextTable{ask:ask_text,add:add_text,less:less_text,selection,visible,child,point,all,kind};
pub fn element(h:HWND)->P{Box::into_raw(Box::new(Element{simple:&SIMPLE_TABLE,text:&TEXT_TABLE,count:Cell::new(1),window:h})) as P}
unsafe fn of(p:P)->&'static Element{unsafe{&*(p as *const Element)}}
unsafe fn outer(p:P)->P{unsafe{(p as *mut u8).sub(std::mem::offset_of!(Element,text)) as P}}
unsafe extern "system" fn ask_simple(p:P,id:*const GUID,out:*mut P)->HRESULT{unsafe{*out=if same(id,UNKNOWN)||same(id,SIMPLE){p}else if same(id,TEXT){(p as *mut u8).add(std::mem::offset_of!(Element,text)) as P}else{*out=null_mut();return NONE;};add_simple(p);S_OK}}
unsafe extern "system" fn add_simple(p:P)->u32{unsafe{let e=of(p);e.count.set(e.count.get()+1);e.count.get()}}
unsafe extern "system" fn less_simple(p:P)->u32{unsafe{let e=of(p);let n=e.count.get()-1;e.count.set(n);if n==0{drop(Box::from_raw(p as *mut Element));}n}}
unsafe extern "system" fn ask_text(p:P,id:*const GUID,out:*mut P)->HRESULT{unsafe{ask_simple(outer(p),id,out)}}
unsafe extern "system" fn add_text(p:P)->u32{unsafe{add_simple(outer(p))}}
unsafe extern "system" fn less_text(p:P)->u32{unsafe{less_simple(outer(p))}}
unsafe extern "system" fn options(_:P,out:*mut i32)->HRESULT{unsafe{*out=1|0x20;S_OK}}
unsafe extern "system" fn pattern(p:P,id:i32,out:*mut P)->HRESULT{unsafe{*out=null_mut();if id==UIA_TextPatternId{return ask_simple(p,&GUID::from_u128(TEXT),out);}S_OK}}
unsafe extern "system" fn value(p:P,id:i32,out:*mut Var)->HRESULT{unsafe{let h=of(p).window;*out=match id{v if v==UIA_ControlTypePropertyId=>Var::int(UIA_DocumentControlTypeId),v if v==UIA_NamePropertyId=>Var::text("Document text"),v if v==UIA_IsKeyboardFocusablePropertyId||v==UIA_IsControlElementPropertyId||v==UIA_IsContentElementPropertyId=>Var::yes(true),v if v==UIA_HasKeyboardFocusPropertyId=>Var::yes(GetFocus()==h),_=>Var::EMPTY};S_OK}}
unsafe extern "system" fn host(p:P,out:*mut P)->HRESULT{unsafe{UiaHostProviderFromHwnd(of(p).window,out)}}
unsafe fn ranges(h:HWND,v:&[(usize,usize)],out:*mut *mut SAFEARRAY)->HRESULT{unsafe{let list:Vec<P>=v.iter().map(|(a,b)|range(h,*a,*b)).collect();*out=array(VT_UNKNOWN,list.len(),|i|list[i]);for p in list{less_range(p);}S_OK}}
unsafe extern "system" fn selection(p:P,out:*mut *mut SAFEARRAY)->HRESULT{unsafe{*out=null_mut();let h=of(outer(p)).window;let Some(c)=core(h) else{return GONE};ranges(h,&[c.range()],out)}}
unsafe extern "system" fn visible(p:P,out:*mut *mut SAFEARRAY)->HRESULT{unsafe{*out=null_mut();let h=of(outer(p)).window;let Some(c)=core(h) else{return GONE};c.layout();let mut r:RECT=std::mem::zeroed();GetClientRect(h,&mut r);
    let mut v:Vec<(usize,usize)>=vec![];for (a,b,q) in lines(c,0,c.s.len()){if q[1]<r.bottom as f64&&q[1]+q[3]>0.0{match v.last_mut(){Some(l) if l.1+1>=a=>l.1=l.1.max(b),_=>v.push((a,b))}}}ranges(h,&v,out)}}
unsafe extern "system" fn child(_:P,_:P,out:*mut P)->HRESULT{unsafe{*out=null_mut();BAD}}
unsafe extern "system" fn point(p:P,at:UiaPoint,out:*mut P)->HRESULT{unsafe{*out=null_mut();let h=of(outer(p)).window;let Some(c)=core(h) else{return GONE};c.layout();let mut q=POINT{x:at.x as i32,y:at.y as i32};ScreenToClient(h,&mut q);let i=c.from_point(q.x,q.y).map_or(0,|v|v.1);*out=range(h,i,i);S_OK}}
unsafe extern "system" fn all(p:P,out:*mut P)->HRESULT{unsafe{*out=null_mut();let h=of(outer(p)).window;let Some(c)=core(h) else{return GONE};*out=range(h,0,c.s.len());S_OK}}
unsafe extern "system" fn kind(_:P,out:*mut i32)->HRESULT{unsafe{*out=1;S_OK}}

// ---- a stretch of text
#[repr(C)]struct RangeTable{ask:unsafe extern "system" fn(P,*const GUID,*mut P)->HRESULT,add:unsafe extern "system" fn(P)->u32,less:unsafe extern "system" fn(P)->u32,copy:unsafe extern "system" fn(P,*mut P)->HRESULT,equal:unsafe extern "system" fn(P,P,*mut i32)->HRESULT,compare:unsafe extern "system" fn(P,i32,P,i32,*mut i32)->HRESULT,expand:unsafe extern "system" fn(P,i32)->HRESULT,
    find_look:unsafe extern "system" fn(P,i32,Var,i32,*mut P)->HRESULT,find:unsafe extern "system" fn(P,BSTR,i32,i32,*mut P)->HRESULT,look:unsafe extern "system" fn(P,i32,*mut Var)->HRESULT,boxes:unsafe extern "system" fn(P,*mut *mut SAFEARRAY)->HRESULT,inside:unsafe extern "system" fn(P,*mut P)->HRESULT,text:unsafe extern "system" fn(P,i32,*mut BSTR)->HRESULT,
    shift:unsafe extern "system" fn(P,i32,i32,*mut i32)->HRESULT,shift_end:unsafe extern "system" fn(P,i32,i32,i32,*mut i32)->HRESULT,join_end:unsafe extern "system" fn(P,i32,P,i32)->HRESULT,select:unsafe extern "system" fn(P)->HRESULT,more:unsafe extern "system" fn(P)->HRESULT,fewer:unsafe extern "system" fn(P)->HRESULT,show:unsafe extern "system" fn(P,i32)->HRESULT,children:unsafe extern "system" fn(P,*mut *mut SAFEARRAY)->HRESULT}
#[repr(C)]struct Stretch{table:&'static RangeTable,count:Cell<u32>,window:HWND,a:Cell<usize>,b:Cell<usize>}
static RANGE_TABLE:RangeTable=RangeTable{ask:ask_range,add:add_range,less:less_range,copy,equal,compare,expand,find_look,find,look,boxes,inside,text,shift,shift_end,join_end,select,more,fewer,show,children};
fn range(h:HWND,a:usize,b:usize)->P{Box::into_raw(Box::new(Stretch{table:&RANGE_TABLE,count:Cell::new(1),window:h,a:Cell::new(a),b:Cell::new(b)})) as P}
/// The stretch and its text; the ends never lie behind the end of the document.
unsafe fn at(p:P)->Option<(&'static Stretch,&'static mut Core)>{unsafe{let r=&*(p as *const Stretch);let c=core(r.window)?;c.layout();let n=c.s.len();r.a.set(r.a.get().min(n));r.b.set(r.b.get().clamp(r.a.get(),n));Some((r,c))}}
unsafe extern "system" fn ask_range(p:P,id:*const GUID,out:*mut P)->HRESULT{unsafe{if same(id,UNKNOWN)||same(id,RANGE){*out=p;add_range(p);S_OK}else{*out=null_mut();NONE}}}
unsafe extern "system" fn add_range(p:P)->u32{unsafe{let r=&*(p as *const Stretch);r.count.set(r.count.get()+1);r.count.get()}}
unsafe extern "system" fn less_range(p:P)->u32{unsafe{let r=&*(p as *const Stretch);let n=r.count.get()-1;r.count.set(n);if n==0{drop(Box::from_raw(p as *mut Stretch));}n}}
unsafe extern "system" fn copy(p:P,out:*mut P)->HRESULT{unsafe{let r=&*(p as *const Stretch);*out=range(r.window,r.a.get(),r.b.get());S_OK}}
unsafe extern "system" fn equal(p:P,q:P,out:*mut i32)->HRESULT{unsafe{if q.is_null(){return BAD;}let (r,s)=(&*(p as *const Stretch),&*(q as *const Stretch));*out=((r.a.get(),r.b.get())==(s.a.get(),s.b.get())) as i32;S_OK}}
unsafe fn end(p:P,which:i32)->usize{unsafe{let r=&*(p as *const Stretch);if which==0{r.a.get()}else{r.b.get()}}}
unsafe extern "system" fn compare(p:P,e:i32,q:P,f:i32,out:*mut i32)->HRESULT{unsafe{if q.is_null(){return BAD;}*out=(end(p,e) as i64-end(q,f) as i64).clamp(-1_000_000_000,1_000_000_000) as i32;S_OK}}
/// The unit of the text around a place: character, format, word, line, paragraph, page or everything.
fn unit(c:&Core,at:usize,u:i32)->(usize,usize){let n=c.s.len();if n==0{return (0,0);}let at=at.min(n);match u{
    0=>{let low=|i:usize|i<n&&(0xdc00..0xe000).contains(&c.s.units[i]);let a=if at>0&&low(at){at-1}else{at};(a,(a+1+low(a+1) as usize).min(n))}
    1=>{let i=at.min(n-1);let same=|k:usize|c.s.look(k)==c.s.look(i);let mut a=i;while a>0&&same(a-1){a-=1;}(a,c.s.look_end(i,n))}
    2=>{let (a,b)=c.word(at);if b>at{(a,b)}else{(at,(at+1).min(n))}}
    3=>c.pages.find(at).map(|(p,k)|{let l=&c.pages.pages[p].lines[k];let a=l.para+l.row.units.start;let e=l.para+l.row.units.end;(a,if l.row.units.end==l.text.len(){(e+1).min(n)}else{e})}).filter(|v|v.0<=at&&at<=v.1).unwrap_or((at,(at+1).min(n))),
    4=>{let q=c.s.para_at(at);(q.start,(q.end+1).min(n))}
    5=>{let v=c.pages.starts();let i=v.partition_point(|s|*s<=at).max(1);(v.get(i-1).copied().unwrap_or(0),v.get(i).copied().unwrap_or(n))}
    _=>(0,n)}}
/// Go over whole units; tells how many there were.
fn walk(c:&Core,mut at:usize,u:i32,count:i32)->(usize,i32){let n=c.s.len();let mut done=0;while done<count.abs(){let next=if count>0{if at>=n{break;}unit(c,at,u).1.max(at+1).min(n)}else{if at==0{break;}unit(c,at-1,u).0.min(at-1)};at=next;done+=1;}(at,if count<0{-done}else{done})}
unsafe extern "system" fn expand(p:P,u:i32)->HRESULT{unsafe{let Some((r,c))=at(p) else{return GONE};let (a,b)=unit(c,r.a.get(),u);r.a.set(a);r.b.set(b);S_OK}}
unsafe extern "system" fn shift(p:P,u:i32,count:i32,out:*mut i32)->HRESULT{unsafe{let Some((r,c))=at(p) else{return GONE};let flat=r.a.get()==r.b.get();let from=unit(c,r.a.get(),u).0;let (mut to,mut done)=walk(c,from,u,count);if count>0&&to>=c.s.len()&&to>from{let last=unit(c,c.s.len()-1,u).0;if last>=from{to=last;done-=1;}}r.a.set(to);r.b.set(if flat{to}else{unit(c,to,u).1.max(to)});*out=done;S_OK}}
unsafe extern "system" fn shift_end(p:P,e:i32,u:i32,count:i32,out:*mut i32)->HRESULT{unsafe{let Some((r,c))=at(p) else{return GONE};let (to,done)=walk(c,end(p,e),u,count);if e==0{r.a.set(to);r.b.set(r.b.get().max(to));}else{r.b.set(to);r.a.set(r.a.get().min(to));}*out=done;S_OK}}
unsafe extern "system" fn join_end(p:P,e:i32,q:P,f:i32)->HRESULT{unsafe{if q.is_null(){return BAD;}let to=end(q,f);let r=&*(p as *const Stretch);if e==0{r.a.set(to);r.b.set(r.b.get().max(to));}else{r.b.set(to);r.a.set(r.a.get().min(to));}S_OK}}
unsafe extern "system" fn find_look(_:P,_:i32,_:Var,_:i32,out:*mut P)->HRESULT{unsafe{*out=null_mut();NOT}}
unsafe extern "system" fn find(p:P,t:BSTR,back:i32,fold:i32,out:*mut P)->HRESULT{unsafe{*out=null_mut();let Some((r,c))=at(p) else{return GONE};let mut q=vec![];if !t.is_null(){let mut k=t;while *k!=0{q.push(*k);k=k.add(1);}}if q.is_empty(){return BAD;}
    let low=|u:u16|if fold!=0{char::from_u32(u as u32).and_then(|c|{let mut l=c.to_lowercase();let v=l.next()?;(l.next().is_none()&&(v as u32)<0x10000).then_some(v as u16)}).unwrap_or(u)}else{u};let q:Vec<u16>=q.into_iter().map(low).collect();let v:Vec<u16>=c.s.units[r.a.get()..r.b.get()].iter().map(|u|low(*u)).collect();let hit=if back!=0{v.windows(q.len()).rposition(|w|w==q)}else{v.windows(q.len()).position(|w|w==q)};if let Some(i)=hit{let a=r.a.get()+i;*out=range(r.window,a,a+q.len());}S_OK}}
unsafe extern "system" fn look(p:P,id:i32,out:*mut Var)->HRESULT{unsafe{*out=Var::EMPTY;let Some((r,c))=at(p) else{return GONE};let (a,b)=(r.a.get(),r.b.get());
    let get=|i:usize|->Option<Var>{let s=c.s.look(i.min(c.s.len().saturating_sub(1)));let q=c.s.format(c.s.para_at(i).end);let colour=|v:u32|Var::int(((v&0xff)<<16|v&0xff00|v>>16&0xff) as i32);Some(match id{
        v if v==UIA_FontSizeAttributeId=>Var::real(s.size as f64/2.0),v if v==UIA_FontWeightAttributeId=>Var::int(if s.bold{700}else{400}),v if v==UIA_IsItalicAttributeId=>Var::yes(s.italic),v if v==UIA_UnderlineStyleAttributeId=>Var::int(s.underline as i32),v if v==UIA_StrikethroughStyleAttributeId=>Var::int(s.strike as i32),
        v if v==UIA_IsSubscriptAttributeId=>Var::yes(s.script==crate::docx::Script::Sub),v if v==UIA_IsSuperscriptAttributeId=>Var::yes(s.script==crate::docx::Script::Super),v if v==UIA_ForegroundColorAttributeId=>colour(s.color),v if v==UIA_BackgroundColorAttributeId=>colour(s.background.unwrap_or(0xffffff)),
        v if v==UIA_IsReadOnlyAttributeId||v==UIA_IsHiddenAttributeId=>Var::yes(false),v if v==UIA_HorizontalTextAlignmentAttributeId=>Var::int(q.align as i32),v if v==UIA_StyleIdAttributeId=>Var::int(if q.heading>0{StyleId_Heading1+q.heading as i32-1}else{StyleId_Normal}),_=>return None})};
    if id==UIA_FontNameAttributeId{let s=c.s.look(a.min(c.s.len().saturating_sub(1))).font.clone();let mut i=a;while i<b{if c.s.look(i).font!=s{return mixed(out);}i=c.s.look_end(i,b);}*out=Var::text(&s);return S_OK;}
    let Some(first)=get(a) else{let mut q=null_mut();let r=UiaGetReservedNotSupportedValue(&mut q);*out=Var::object(q);return r;};let mut i=a;while i<b{let v=get(i).unwrap();if v.v!=first.v{return mixed(out);}i=c.s.look_end(i,b).min(c.s.para_at(i).end+1).max(i+1);}*out=first;S_OK}}
unsafe fn mixed(out:*mut Var)->HRESULT{unsafe{let mut q=null_mut();let r=UiaGetReservedMixedAttributeValue(&mut q);*out=Var::object(q);r}}
/// Parts of a stretch line by line, with left, top, width and height in the window.
fn lines(c:&Core,a:usize,b:usize)->Vec<(usize,usize,[f64;4])>{let mut v=vec![];let k=c.view.k;for (n,l,t) in &c.view.sheets{let Some(p)=c.pages.pages.get(*n) else{continue};for q in p.lines.iter().filter(|q|!q.again){let (x,y)=(q.para+q.row.units.start,q.para+q.row.units.end);if y<a||x>b||y==a&&a<b&&y>x{continue;}let (s,e)=(x.max(a),y.min(b).max(x.max(a)));let (u,w)=(q.text.x_of(&q.row,s-q.para),q.text.x_of(&q.row,e-q.para));v.push((s,e,[(*l as f32+(q.x+u.min(w))*k) as f64,(*t as f32+q.top*k) as f64,((u-w).abs()*k).max(1.0) as f64,((q.bottom-q.top)*k) as f64]));}}v}
unsafe extern "system" fn boxes(p:P,out:*mut *mut SAFEARRAY)->HRESULT{unsafe{*out=null_mut();let Some((r,c))=at(p) else{return GONE};let mut q:RECT=std::mem::zeroed();GetClientRect(r.window,&mut q);let mut o=POINT{x:0,y:0};ClientToScreen(r.window,&mut o);let mut v:Vec<f64>=vec![];if r.a.get()<r.b.get(){for (_,_,b) in lines(c,r.a.get(),r.b.get()){if b[1]>=q.bottom as f64||b[1]+b[3]<=0.0{continue;}v.extend([b[0]+o.x as f64,b[1]+o.y as f64,b[2],b[3]]);}}*out=array(VT_R8,v.len(),|i|&v[i] as *const f64 as *const c_void);S_OK}}
unsafe extern "system" fn inside(p:P,out:*mut P)->HRESULT{unsafe{*out=element((*(p as *const Stretch)).window);S_OK}}
unsafe extern "system" fn text(p:P,most:i32,out:*mut BSTR)->HRESULT{unsafe{*out=std::ptr::null();let Some((r,c))=at(p) else{return GONE};let mut v:Vec<u16>=vec![];let mut i=r.a.get();while i<r.b.get()&&(most<0||v.len()<most as usize){match c.s.units[i]{65529|65531=>i+=1,7=>v.push(9),13=>v.push(10),11=>v.push(10),65532=>{let s=c.s.look(i);let name=s.image.as_ref().and_then(|m|m.object.as_ref()).map(|o|if o.alt.is_empty(){o.label().to_owned()}else{o.alt.clone()}).unwrap_or_else(||"Picture".into());v.extend(format!("[{name}]").encode_utf16());},u=>v.push(u)}i+=1;}if most>=0{v.truncate(most as usize);}*out=bstr(&v);S_OK}}
unsafe extern "system" fn select(p:P)->HRESULT{unsafe{let Some((r,_))=at(p) else{return GONE};let v=[r.a.get() as i32,r.b.get() as i32];SendMessageW(r.window,0x437,0,v.as_ptr() as isize);S_OK}}
unsafe extern "system" fn more(_:P)->HRESULT{NOT}unsafe extern "system" fn fewer(_:P)->HRESULT{NOT}
unsafe extern "system" fn show(p:P,_:i32)->HRESULT{unsafe{let Some((r,c))=at(p) else{return GONE};let old=c.range();select(p);SendMessageW(r.window,0xb7,0,0);let v=[old.0 as i32,old.1 as i32];SendMessageW(r.window,0x437,0,v.as_ptr() as isize);S_OK}}
unsafe extern "system" fn children(_:P,out:*mut *mut SAFEARRAY)->HRESULT{unsafe{*out=array(VT_UNKNOWN,0,|_|null_mut());S_OK}}

// ---- the window
pub unsafe fn answer(h:HWND,w:WPARAM,l:LPARAM)->Option<LRESULT>{unsafe{if l as i32!=UiaRootObjectId{return None;}let p=element(h);let r=UiaReturnRawElementProvider(h,w,l,p);less_simple(p);Some(r)}}
pub unsafe fn told(h:HWND,changed:bool){unsafe{if UiaClientsAreListening()==0{return;}let p=element(h);if changed{UiaRaiseAutomationEvent(p,UIA_Text_TextChangedEventId);}UiaRaiseAutomationEvent(p,UIA_Text_TextSelectionChangedEventId);less_simple(p);}}
pub unsafe fn closed(h:HWND){unsafe{UiaReturnRawElementProvider(h,0,0,null_mut());}}
#[cfg(test)]mod tests{use super::*;
unsafe fn words(p:P)->String{unsafe{let mut s:BSTR=std::ptr::null();assert_eq!(text(p,-1,&mut s),S_OK);let n=SysStringLen(s) as usize;let t=if n==0{String::new()}else{String::from_utf16_lossy(std::slice::from_raw_parts(s,n))};SysFreeString(s);t}}
#[test]fn a_reader_can_walk_through_the_text(){unsafe{
    let h=crate::text_control::tests::made("One two three\nSecond line\nEnd");let e=element(h);let mut t=null_mut();assert_eq!(pattern(e,UIA_TextPatternId,&mut t),S_OK);let mut r=null_mut();assert_eq!(all(t,&mut r),S_OK);assert_eq!(words(r),"One two three\nSecond line\nEnd");
    let mut n=0;let mut w=null_mut();copy(r,&mut w);expand(w,2);assert_eq!(words(w).trim(),"One");shift(w,2,1,&mut n);assert_eq!((n,words(w).trim()),(1,"two"));shift(w,4,1,&mut n);assert_eq!((n,words(w).as_str()),(1,"Second line\n"));shift(w,4,-5,&mut n);assert_eq!((n,words(w).as_str()),(-1,"One two three\n"));
    // To the end and back, for every unit, without standing still.
    for u in 0..7{let mut q=null_mut();copy(r,&mut q);expand(q,u);let mut all=words(q);let mut k=0;loop{shift(q,u,1,&mut n);if n==0{break;}all.push_str(&words(q));k+=1;assert!(k<100,"unit {u}");}assert_eq!(all,"One two three\nSecond line\nEnd","unit {u}");less_range(q);}
    let mut f=null_mut();let s=bstr(&"SECOND".encode_utf16().collect::<Vec<_>>());find(r,s,0,1,&mut f);assert_eq!(words(f),"Second");SysFreeString(s);select(f);assert_eq!(core(h).unwrap().range(),(14,20));
    let mut v=Var::EMPTY;look(f,UIA_FontWeightAttributeId,&mut v);assert_eq!((v.vt,v.v),(VT_I4,400));let mut b=null_mut();boxes(f,&mut b);assert!(!b.is_null());assert_eq!((*b).rgsabound[0].cElements,4);SafeArrayDestroy(b);
    for p in [f,w,r]{assert_eq!(less_range(p),0);}less_text(t);assert_eq!(less_simple(e),0);DestroyWindow(h);
}}
}

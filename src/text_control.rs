//! The editor's own text control. It answers the messages of the Windows rich text control that
//! the editor uses, keeps the text in a `Store` and shows it on real pages.
use crate::{docx::{self,Align,Document,ListKind,PageSetup,Script,Style},text_lines::Shaper,text_pages::{self,Cache,Pages,Section},text_store::*};
use std::{cell::RefCell,collections::HashMap,ffi::c_void,ptr::{null,null_mut}};
use windows_sys::Win32::{Foundation::*,Graphics::Gdi::*,System::{DataExchange::*,LibraryLoader::GetModuleHandleW,Memory::*},UI::{Input::KeyboardAndMouse::*,WindowsAndMessaging::*}};
pub const CLASS:&str="RustOfficeText";const U:u32=WM_USER;const TICK:usize=71;
#[repr(C)]#[derive(Clone,Copy,Default)]struct Span{min:i32,max:i32}
/// CHARFORMAT2W and PARAFORMAT2.
#[repr(C)]struct Chars{size:u32,mask:u32,effects:u32,height:i32,offset:i32,color:u32,charset:u8,pitch:u8,face:[u16;32],weight:u16,spacing:i16,background:u32,lcid:u32,cookie:u32,style:i16,kerning:u16,line:u8,animation:u8,author:u8,line_color:u8}
#[repr(C)]struct Paras{size:u32,mask:u32,numbering:u16,effects:u16,start:i32,right:i32,offset:i32,align:u16,tabs:i16,stops:[i32;32],before:i32,after:i32,line:i32,style:i16,rule:u8,outline:u8,rest:[u16;8]}
#[repr(C,packed(4))]struct GetText{cb:u32,flags:u32,page:u32,default:*const u8,used:*mut i32}
#[repr(C)]struct FindText{range:Span,text:*const u16,result:Span}
#[repr(C)]struct TextRange{range:Span,text:*mut u16}
#[repr(C)]struct Note{head:windows_sys::Win32::UI::Controls::NMHDR,range:Span,kind:u16}
/// Where the sheets stand in the window. The editor sets it, the control only reads it.
#[derive(Clone,Default)]pub struct View{/// Pixels for each twip and the corners of the sheets that can be seen.
    pub k:f32,pub sheets:Vec<(usize,i32,i32)>}
/// What the editor does for the control.
#[derive(Clone,Copy)]pub struct Host{pub paint:unsafe fn(HWND,HDC,RECT),/// Bring the cursor into view.
    pub reveal:unsafe fn(HWND),/// Scroll by some pixels while a selection is drawn past the edge.
    pub scroll:unsafe fn(HWND,i32),pub from_rtf:unsafe fn(HWND,&[u8])->std::io::Result<Document>,pub page:unsafe fn(HWND)->i32}
pub struct Core{pub s:Store,/// Paper of the last part.
    pub paper:docx::PageSetup,/// Headers and footers of the sections.
    pub parts:docx::PageParts,plain:docx::PageParts,/// The text is a footer that stands this far above the lower edge.
    pub foot:Option<i32>,/// The text is a table that begins here on its page.
    pub spot:Option<(i32,i32)>,pub sections:Vec<Section>,pub pages:Pages,cache:Cache,laid:Option<u64>,pub anchor:usize,pub active:usize,/// Look for the next letter when it is not that of its neighbour.
    next:Option<Style>,base:Style,pub view:View,host:Option<Host>,modified:bool,quiet:u32,limit:usize,goal:Option<f32>,drag:Option<(usize,usize,u8)>,/// Where the mouse was last seen during a drag.
    mouse:Option<(i32,i32)>,clicks:(u32,u32,i32,i32),hidden:bool,caret:bool,high:u16,/// Rises with every change of text or formatting.
    pub stamp:u64}
impl Default for Core{fn default()->Self{Self{s:Store::default(),paper:PageSetup::default(),parts:Default::default(),plain:Default::default(),foot:None,spot:None,sections:vec![],pages:Pages::default(),cache:Cache::default(),laid:None,anchor:0,active:0,next:None,base:Style::default(),view:View::default(),host:None,modified:false,quiet:0,limit:docx::MAX_TEXT,goal:None,drag:None,mouse:None,clicks:(0,0,0,0),hidden:false,caret:false,high:0,stamp:0}}}
thread_local!{static SHAPER:RefCell<Shaper>=RefCell::new(Shaper::default());static LOOSE:RefCell<HashMap<usize,()>>=RefCell::default();
    /// What was copied last here, with the clipboard's own counter.
    static COPIED:RefCell<Option<(u32,Document)>>=const{RefCell::new(None)};}
/// Fonts are shared by all documents of the thread.
pub fn with_shaper<R>(f:impl FnOnce(&mut Shaper)->R)->R{SHAPER.with(|s|f(&mut s.borrow_mut()))}
/// The contents of a control. None for another kind of window.
pub unsafe fn core<'a>(h:HWND)->Option<&'a mut Core>{unsafe{if h.is_null(){return None;}let mut name=[0u16;32];let n=GetClassNameW(h,name.as_mut_ptr(),32);if n as usize!=CLASS.len()||!CLASS.encode_utf16().eq(name[..n as usize].iter().copied()){return None;}(GetWindowLongPtrW(h,0) as *mut Core).as_mut()}}
pub fn register(){static ONCE:std::sync::Once=std::sync::Once::new();ONCE.call_once(||unsafe{let name=wide(CLASS);let c=WNDCLASSW{style:CS_DBLCLKS,lpfnWndProc:Some(proc),cbWndExtra:std::mem::size_of::<usize>() as i32,hInstance:GetModuleHandleW(null()),hCursor:LoadCursorW(null_mut(),IDC_IBEAM),lpszClassName:name.as_ptr(),..std::mem::zeroed()};RegisterClassW(&c);});}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain([0]).collect()}
fn swap(c:u32)->u32{(c&255)<<16|c&0xff00|c>>16&255}
fn letter(u:u16)->u8{match u{0|32|9|10..=13|7|0xa0|65529|65531=>0,_ if (0x20..0x30).contains(&u)||(0x3a..0x41).contains(&u)||(0x5b..0x5f).contains(&u)||u==0x60||(0x7b..0x7f).contains(&u)||(0x2010..0x2070).contains(&u)&&u!=0x2019||u==OBJECT=>1,_=>2}}
/// Links are shown with their address, and found again by it.
fn shown(d:&Document)->std::borrow::Cow<'_,Document>{
    let has=|p:&docx::Paragraph|p.runs.iter().any(|r|r.style.link.is_some());if !d.paragraphs.iter().any(has)&&!d.tables.iter().flat_map(|t|&t.rows).flat_map(|r|&r.cells).flat_map(|c|&c.paragraphs).any(has){return std::borrow::Cow::Borrowed(d);}
    let mut d=d.clone();let fix=|p:&mut docx::Paragraph|if has(p){for (i,t) in (0..p.runs.len()).map(|i|docx::displayed(&p.runs,i)).collect::<Vec<_>>().into_iter().enumerate(){p.runs[i].text=t;}};d.paragraphs.iter_mut().for_each(fix);d.tables.iter_mut().flat_map(|t|&mut t.rows).flat_map(|r|&mut r.cells).flat_map(|c|&mut c.paragraphs).for_each(fix);std::borrow::Cow::Owned(d)
}
#[repr(C,packed(4))]struct Stream{cookie:usize,error:u32,call:Option<unsafe extern "system" fn(usize,*mut u8,i32,*mut i32)->u32>}
impl Core{
    pub fn range(&self)->(usize,usize){(self.anchor.min(self.active),self.anchor.max(self.active))}
    pub fn layout(&mut self){if self.laid==Some(self.s.version){return;}self.sections=self.s.parts_of().into_iter().chain(Some((usize::MAX,self.paper))).map(|(end,setup)|{let heads=if self.plain.pool.is_empty(){docx::preserve::heads::flat(&self.plain)}else{setup.heads};let room=(!self.parts.pool.is_empty()).then(||crate::text_heads::room(&self.parts,PageSetup{heads,..setup}));Section{end,setup,heads,room,even:self.parts.even}}).collect();if self.foot.is_some(){self.sections[0].setup.top=0;}if let Some((x,y))=self.spot{let q=&mut self.sections[0].setup;(q.left,q.top,q.right,q.bottom)=(x,y,0,0);}let (s,sec,c)=(&self.s,&self.sections,&mut self.cache);self.pages=with_shaper(|f|text_pages::layout(s,sec,f,c));
        // A footer grows upwards.
        if let Some(down)=self.foot{let (a,b)=crate::text_heads::extent(&self.pages.pages[0]);let top=(self.paper.height-down-(b-a).max(0.0).ceil() as i32).max(0);self.sections[0].setup.top=top;let sec=&self.sections;self.pages=with_shaper(|f|text_pages::layout(s,sec,f,c));}self.laid=Some(self.s.version);}
    pub fn relayout(&mut self){self.laid=None;self.layout();}
    pub fn set_paper(&mut self,p:PageSetup){if self.paper!=p{self.paper=p;self.laid=None;}}
    /// Show another text and give back the one that was here, with everything that can be undone.
    pub fn exchange_text(&mut self,mut s:Store)->Store{s.version=s.version.max(self.s.version)+1;self.anchor=0;self.active=0;self.next=None;self.laid=None;self.goal=None;self.stamp+=1;std::mem::replace(&mut self.s,s)}
    /// Headers and footers as the document has them.
    pub fn set_parts(&mut self,p:&docx::PageParts){if self.plain!=*p{self.plain=p.clone();self.parts=if p.pool.is_empty()&&!p.has_header()&&!p.has_footer(){docx::PageParts{even:p.even,..Default::default()}}else{docx::preserve::heads::enriched(p)};self.laid=None;}}
    /// The part that holds a place.
    pub fn part_at(&mut self,at:usize)->usize{self.layout();self.sections.iter().position(|s|at<s.end).unwrap_or(self.sections.len()-1)}
    /// End a part at a paragraph mark, or at a new one; gives the place of the mark.
    pub fn end_part(&mut self,at:usize,mark:Option<usize>,paper:PageSetup)->usize{let look=self.typing();let mut m=mark.unwrap_or(at);self.step(false,|c|{if mark.is_none(){let at=c.s.snug(at);c.s.insert(at,&[PARA],look);m=at;}c.s.reformat(m..m,|p|p.section=Some(paper));});m}
    /// Forget where a part ends, so that its text takes the paper of the next.
    pub fn join_part(&mut self,n:usize){self.layout();if n+1<self.sections.len(){let at=self.sections[n].end-1;self.step(false,|c|c.s.reformat(at..at,|p|p.section=None));}}
    /// Change the paper of a part that is not the last one.
    pub fn set_part(&mut self,n:usize,f:impl Fn(PageSetup)->PageSetup){self.layout();if n+1<self.sections.len(){let at=self.sections[n].end-1;self.step(false,|c|c.s.reformat(at..at,|p|p.section=p.section.map(&f)));}}
    /// The look that the next letter gets.
    pub fn typing(&self)->Style{if let Some(s)=&self.next{return s.clone();}let (a,b)=self.range();let q=self.s.para_at(a);let at=if a<b{a}else if a>q.start{a-1}else{a};if self.s.len()==0{return self.base.clone();}let s=self.s.look(at.min(self.s.len()-1)).clone();
        // Words typed into a text field belong to it, others stand outside of fields.
        let field=s.field.clone().filter(|f|match f.kind{docx::FieldKind::Text=>a<b||!f.hint,docx::FieldKind::Date=>a<b||self.s.look(a).field.as_ref().is_some_and(|g|g.id==f.id),_=>false}).map(|f|if f.hint{std::sync::Arc::new(docx::Field{hint:false,..(*f).clone()})}else{f});let color=if field.is_some()&&s.field.as_ref().is_some_and(|f|f.hint){0}else{s.color};Style{image:None,link:None,field,color,..(*s).clone()}}
    /// Put text with its own look in place of a range; the cursor follows it.
    pub fn exchange(&mut self,r:std::ops::Range<usize>,text:&str,look:Style){let t:Vec<u16>=text.encode_utf16().collect();self.step(false,|c|{c.s.delete(r.clone());let n=c.s.insert(r.start,&t,look);c.anchor=r.start+n;c.active=c.anchor;});self.next=None;}
    /// The same as a part of the step before.
    pub fn exchange_quietly(&mut self,r:std::ops::Range<usize>,text:&str,look:Style){self.exchange(r,text,look);self.s.join();}
    /// The unit under a point in the window.
    pub fn over(&self,x:i32,y:i32)->Option<usize>{let (_,at)=self.from_point(x,y)?;[Some(at),at.checked_sub(1)].into_iter().flatten().find(|i|*i<self.s.len()&&matches!((self.to_point(*i),self.to_point(*i+1)),(Some(a),Some(b)) if y>=a.1&&y<a.1+a.2&&x>=a.0&&(b.1!=a.1||x<b.0)))}
    pub fn load(&mut self,d:&Document){let v=self.s.version;self.s=Store::load(&shown(d));self.s.version=v+1;self.anchor=0;self.active=0;self.next=None;self.laid=None;self.goal=None;self.stamp+=1;}
    fn place(&mut self,anchor:usize,active:usize){let a=self.s.snug(anchor);let b=self.s.snug(active);if (a,b)!=(self.anchor,self.active){self.next=None;self.s.seal();}self.anchor=a;self.active=b;}
    pub fn step(&mut self,typing:bool,f:impl FnOnce(&mut Self)){let sel=(self.anchor,self.active);self.s.begin(sel,typing);f(self);self.anchor=self.anchor.min(self.s.len());self.active=self.active.min(self.s.len());let sel=(self.anchor,self.active);self.s.end(sel);self.modified=true;self.goal=None;self.stamp+=1;}
    fn clear(&mut self){let (a,b)=self.range();if a<b{self.s.delete(a..b);self.anchor=self.s.snug(a);self.active=self.anchor;}}
    /// Replace the selection with plain text.
    pub fn write(&mut self,t:&[u16],typing:bool){
        // Inside a field that waits for words they replace its hint; a field that is set in other ways stays whole.
        if self.anchor==self.active&&self.s.has_fields()&&self.active>0&&self.active<self.s.len(){let at=self.active;let id=|s:&Self,i:usize|s.s.look(i).field.as_ref().map(|f|f.id);if let Some(f)=self.s.look(at).field.clone().filter(|f|id(self,at-1)==Some(f.id)){
            let mut a=at;while a>0&&id(self,a-1)==Some(f.id){a-=1;}let mut b=at;while b<self.s.len()&&id(self,b)==Some(f.id){b+=1;}match f.kind{docx::FieldKind::Text|docx::FieldKind::Date=>if f.hint{self.anchor=a;self.active=b;},_=>{self.anchor=b;self.active=b;}}}}
let look=self.typing();let room=self.limit.saturating_sub(self.s.len());let t=&t[..t.len().min(room)];self.step(typing,|c|{c.clear();let at=c.s.snug(c.active);let n=c.s.insert(at,t,look);let n=if n>t.len()&&t.last()!=Some(&PARA){n-1}else{n};c.anchor=at+n;c.active=at+n;});self.next=None;}
    /// Another look of the object at a place, which stays selected.
    /// Put a whole document in place of this one; can be undone.
    pub fn refill(&mut self,d:&Document,at:usize){self.step(false,|c|{c.s.refill(d);c.anchor=at;c.active=at;});self.next=None;}
    pub fn replace_object(&mut self,at:usize,img:docx::pictures::Image){self.step(false,|c|{c.s.restyle(at..at+1,|s|s.image=Some(img.clone()));c.anchor=at;c.active=at+1;});}
    /// 0 lower, 1 upper, 2 title, 4 sentence, 5 toggled. Letters whose other case is longer stay.
    pub fn change_case(&mut self,r:std::ops::Range<usize>,kind:i32)->bool{let r=r.start.min(self.s.len())..r.end.min(self.s.len());let mut u=self.s.units[r.clone()].to_vec();let one=|v:u16,up:bool|{let Some(c)=char::from_u32(v as u32) else{return v};let t:Vec<char>=if up{c.to_uppercase().collect()}else{c.to_lowercase().collect()};if t.len()==1&&(t[0] as u32)<0x10000{t[0] as u32 as u16}else{v}};
        let mut start=true;let mut word=false;for v in &mut u{let c=char::from_u32(*v as u32).unwrap_or('x');match kind{0=>*v=one(*v,false),1=>*v=one(*v,true),2=>{if c.is_alphanumeric(){*v=one(*v,!word);word=true;}else if c!='\''&&c!='\u{2019}'{word=false;}}4=>{if c.is_alphanumeric(){*v=one(*v,start);start=false;}else if matches!(*v,PARA|CELL|46|33|63){start=true;}}_=>*v=if c.is_uppercase(){one(*v,false)}else{one(*v,true)}}}
        if u==self.s.units[r.clone()]{return false;}self.step(false,|c|c.s.respell(r.start,&u));true}
    /// Replace the selection with part of a document. Its last paragraph joins the text behind it.
    pub fn insert(&mut self,d:&Document){let d=&*shown(d);self.step(false,|c|{c.clear();let mut at=c.s.snug(c.active);let q=c.s.para_at(at);let inside=c.s.in_table(at);let mut d=std::borrow::Cow::Borrowed(d);
        if inside&&!d.tables.is_empty(){// Rows inside a cell become lines of text.
            let mut v=Document{paragraphs:vec![],tables:vec![],setup:d.setup,parts:d.parts.clone()};for i in 0..=d.paragraphs.len(){for t in d.tables.iter().filter(|t|t.at==i){for r in &t.rows{v.paragraphs.extend(r.cells.iter().flat_map(|c|c.paragraphs.clone()));}}v.paragraphs.extend(d.paragraphs.get(i).cloned());}d=std::borrow::Cow::Owned(v);}
        let first=d.tables.iter().any(|t|t.at==0);let ends=d.paragraphs.is_empty()||d.tables.iter().any(|t|t.at==d.paragraphs.len());let empty=q.is_empty();
        if first&&at>q.start{at+=c.s.insert(at,&[PARA],Style::default());}
        let many=d.paragraphs.len()>1||first||ends;let (p,tail)=c.s.piece(&d,true);if c.s.len()+p.units.len()>c.limit{return;}
        // Text in front of the piece keeps its own paragraph format.
        let keep=(many&&at>q.start&&!first).then(||(**c.s.format(c.s.para_at(at).end)).clone());
        if ends&&at==c.s.para_at(at).end&&c.s.units.get(at)!=Some(&PARA)&&!first&&false{at+=0;}let n=c.s.put(at,p);
        if let Some(k)=keep{c.s.reformat(at..at,|p|{let runs=std::mem::take(&mut p.runs);*p=k.clone();p.runs=runs;});}
        if empty&&let Some(t)=tail{c.s.reformat(at+n..at+n,|p|*p=t.clone());}
        c.anchor=at+n;c.active=at+n;});self.next=None;}
    pub fn word(&self,at:usize)->(usize,usize){let n=self.s.len();if n==0{return(0,0);}let at=at.min(n);let k=if at<n&&letter(self.s.units[at])>0||at==0{letter(*self.s.units.get(at).unwrap_or(&32))}else{letter(self.s.units[at-1])};let mut a=at;while a>0&&letter(self.s.units[a-1])==k&&!frame(self.s.units[a-1])&&self.s.units[a-1]!=PARA{a-=1;}let mut b=at;while b<n&&letter(self.s.units[b])==k&&!frame(self.s.units[b])&&self.s.units[b]!=PARA{b+=1;}while k>0&&b<n&&self.s.units[b]==32{b+=1;}(a,b)}
    /// The next place where the cursor can stand.
    fn beside(&self,at:usize,on:bool)->usize{let n=self.s.len();let mut i=at;loop{if on{if i>=n{return at;}i+=1;}else{if i==0{return at;}i-=1;}
        if i<n&&(0xdc00..0xe000).contains(&self.s.units[i])&&i>0{continue;}if i<n&&(self.s.units[i]==ROW&&false||self.s.units[i]==ROW_END)||i>0&&matches!(self.s.units[i-1],ROW|ROW_END)&&self.s.units.get(i)==Some(&PARA)||self.s.units.get(i)==Some(&ROW)&&(i==0||self.s.units[i-1]==PARA){continue;}
        // Letters that join stay together.
        if i>0&&i<n&&!matches!(self.s.units[i],PARA)&&!frame(self.s.units[i]){let q=self.s.para_at(i);if q.contains(&i)&&self.pages.pages.iter().flat_map(|p|&p.lines).find(|l|l.para==q.start).is_some_and(|l|i-q.start<l.text.len()&&!l.text.stop(i-q.start)){continue;}}return i;}}
    fn jump(&self,at:usize,on:bool)->usize{let u=&self.s.units;let mut i=at;if on{if i<u.len()&&letter(u[i])>0{let k=letter(u[i]);while i<u.len()&&letter(u[i])==k{i+=1;}}else if i<u.len(){i+=1;}while i<u.len()&&u[i]==32{i+=1;}}else{while i>0&&u[i-1]==32{i-=1;}if i>0&&letter(u[i-1])>0{let k=letter(u[i-1]);while i>0&&letter(u[i-1])==k{i-=1;}}else{i=i.saturating_sub(1);}}self.s.snug(i)}
    /// The line above or below, at the same distance from the left.
    fn vertical(&mut self,at:usize,by:i32)->usize{self.layout();let Some((page,x,top,bottom))=self.pages.caret(at) else{return at};let x=*self.goal.get_or_insert(x);
        let line=|p:usize|->Vec<&text_pages::Line>{self.pages.pages.get(p).map(|q|q.lines.iter().filter(|l|!l.again).collect()).unwrap_or_default()};let mid=(top+bottom)/2.0;let far=|l:&&&text_pages::Line|(l.x-x).max(x-l.x-l.row.w).max(0.0);let set=self.pages.pages[page].setup;let col=|v:f32|if set.columns>1{let w=(set.width-set.left-set.right+set.gutter) as f32/set.columns as f32;((v-set.left as f32)/w).floor()}else{0.0};
        let v=line(page);let next=v.iter().filter(|l|(if by>0{l.top>=mid}else{l.bottom<=mid})&&col(l.x)==col(x)).min_by(|a,b|{let d=|l:&&&text_pages::Line|(if by>0{l.top-mid}else{mid-l.bottom})*4.0+far(l);d(a).total_cmp(&d(b))}).map(|l|(page,(l.top+l.bottom)/2.0));
        let (p,y)=match next{Some(v)=>v,None=>{let q=page as i32+by.signum();if q<0||q as usize>=self.pages.pages.len(){return if by>0{self.s.len()}else{0};}(q as usize,if by>0{0.0}else{1e6})}};self.pages.hit(p,x,y).unwrap_or(at)}
    fn edge(&mut self,at:usize,end:bool)->usize{self.layout();let Some((p,k))=self.pages.find(at) else{return at};let l=&self.pages.pages[p].lines[k];if end{l.para+l.text.at_x(&l.row,1e6).max(l.row.units.end.saturating_sub(1).max(l.row.units.start)*((l.row.units.end<l.text.len()) as usize))}else{l.para+l.row.units.start}}
    fn chars(&self,c:&mut Chars,selected:bool){
        let (a,b)=self.range();let mut mask=0xffff_ffffu32;let first=if selected{self.typing()}else{self.base.clone()};if selected&&a<b{let mut at=a;while at<b{let end=self.s.look_end(at,b);if self.s.units[at..end].iter().all(|u|frame(*u)||*u==PARA)&&b-a>1{at=end;continue;}let s=self.s.look(at);let mut off=|d:bool,m:u32|if d{mask&=!m};off(s.bold!=first.bold,1);off(s.italic!=first.italic,2);off(s.underline!=first.underline,4);off(s.strike!=first.strike,8);off(s.size!=first.size,0x8000_0000);off(s.font!=first.font,0x2000_0000);off(s.color!=first.color,0x4000_0000);off(s.background!=first.background,0x0400_0000);off(s.script!=first.script,0x3_0000);at=end;}}
        let s=&first;c.mask=mask;c.effects=s.bold as u32|(s.italic as u32)<<1|(s.underline as u32)<<2|(s.strike as u32)<<3|if s.background.is_none(){0x0400_0000}else{0}|if s.color==0{0x4000_0000}else{0}|match s.script{Script::Sub=>0x1_0000,Script::Super=>0x2_0000,_=>0};
        c.height=s.size as i32*10;c.color=swap(s.color);c.background=swap(s.background.unwrap_or(0xffffff));c.weight=if s.bold{700}else{400};c.line=s.underline as u8;c.face=[0;32];for (d,u) in c.face.iter_mut().zip(s.font.encode_utf16().take(31)){*d=u;}
    }
    fn set_chars(&mut self,c:&Chars,which:usize){
        let (m,e)=(c.mask,c.effects);let face=(m&0x2000_0000!=0).then(||String::from_utf16_lossy(&c.face).trim_end_matches('\0').split('\0').next().unwrap_or("").to_owned()).filter(|f|!f.is_empty());let (size,color,back)=(c.height,swap(c.color),swap(c.background));
        let f=move |s:&mut Style|{if m&1!=0{s.bold=e&1!=0;}if m&2!=0{s.italic=e&2!=0;}if m&4!=0{s.underline=e&4!=0;}if m&8!=0{s.strike=e&8!=0;}if m&0x8000_0000!=0{s.size=((size+5)/10).clamp(2,1638*2) as u16;s.script_fonts.cs_size=None;}if m&0x4000_0000!=0{s.color=if e&0x4000_0000!=0{0}else{color};}if m&0x0400_0000!=0{s.background=if e&0x0400_0000!=0{None}else{Some(back)};}if m&0x3_0000!=0{s.script=if e&0x1_0000!=0{Script::Sub}else if e&0x2_0000!=0{Script::Super}else{Script::Normal};}if let Some(n)=&face&&s.font!=*n{s.font=n.clone();s.script_fonts=Default::default();}};
        if which==0{f(&mut self.base);return;}let (a,b)=if which&4!=0{(0,self.s.len())}else{self.range();self.range()};
        if a==b{let mut s=self.typing();f(&mut s);if self.s.len()==0{self.base=s.clone();}else{let q=self.s.para_at(a);if q.is_empty()&&q.end<self.s.len(){// An empty line keeps its look when the cursor leaves it.
            let t=s.clone();self.step(false,|c|c.s.restyle(q.end..q.end+1,|v|*v=t.clone()));}}self.next=Some(s);self.stamp+=1;return;}
        self.step(false,|c|c.s.restyle(a..b,&f));self.next=None;
    }
    fn paras(&self,p:&mut Paras){let (a,b)=self.range();let q=self.s.para_at(a);let f=self.s.format(q.end).clone();let mut mask=0xffff_ffffu32;let mut at=q.end+1;while at<b{let r=self.s.para_at(at);let g=self.s.format(r.end.min(self.s.len()));if !matches!(self.s.units.get(r.end),Some(&ROW)|Some(&ROW_END)){let mut off=|d:bool,m:u32|if d{mask&=!m};off(g.align!=f.align,8);off(g.list!=f.list,0x20);off(g.heading!=f.heading,0x400);off(g.spacing.line!=f.spacing.line,0x100);off(g.spacing.before!=f.spacing.before,0x40);off(g.spacing.after!=f.spacing.after,0x80);off(g.spacing.left!=f.spacing.left||g.spacing.first!=f.spacing.first,1);off(g.spacing.right!=f.spacing.right,2);}at=r.end+1;}
        p.mask=mask;p.align=match f.align{Align::Left=>1,Align::Right=>2,Align::Center=>3,Align::Justify=>4};let s=f.spacing;let (left,first)=f.indent();p.start=left+first;p.offset=-first;p.right=s.right;p.before=s.before;p.after=s.after;(p.rule,p.line)=match s.line{240=>(0,240),360=>(1,360),480=>(2,480),v=>(5,v/12)};p.numbering=match f.list{ListKind::Bullet=>1,ListKind::Decimal=>2,_=>0};p.style=-(f.heading as i16)-1;p.effects=if self.s.in_table(a){0x4000}else{0}|(f.keep&6) as u16|if f.page_break_before{8}else{0};p.tabs=0;}
    fn set_paras(&mut self,p:&Paras){let m=p.mask;let (a,b)=self.range();let (al,start,offset,right,before,after,rule,line,num,style,e)=(p.align,p.start,p.offset,p.right,p.before,p.after,p.rule,p.line,p.numbering,p.style,p.effects);
        // An item set below another one belongs to its list.
        let near=self.s.para_at(a).start.checked_sub(1).map(|i|self.s.format(i).clone()).filter(|q|q.num.is_some());
        self.step(false,|c|c.s.reformat(a..b,|q|{if m&8!=0{q.align=match al{2=>Align::Right,3=>Align::Center,4=>Align::Justify,_=>Align::Left};}
            let (mut left,mut first)=q.indent();let usual=q.list_level().map(|l|(l.left,l.first))==Some((left,first));let mut joined=false;if m&0x20!=0{let new=match num{0=>ListKind::None,1=>ListKind::Bullet,_=>ListKind::Decimal};if new!=q.list{if new==ListKind::None{if usual{(left,first)=(0,0);}q.level=0;q.num=None;}else if q.list==ListKind::None{if let Some(n)=near.as_ref().filter(|n|n.list==new){q.num=n.num.clone();q.level=n.level;(left,first)=n.indent();joined=true;}else if m&5==0{(left,first)=(left+720,-360);}}else{q.num=None;if usual{(left,first)=(720*(q.level as i32+1),-360);}}q.list=new;}}let _=joined;
            let begin=left+first;if m&4!=0{first=-offset;}if m&1!=0{left=start-first;}else if m&0x8000_0000!=0{left=(begin+start).max(0)-first;}else if m&4!=0{left=begin-first;}(left,first)=(left.clamp(0,28800),first.clamp(-14400,14400));if q.list!=ListKind::None&&q.num.is_none()&&(left,first)==(720*(q.level as i32+1),-360){(left,first)=(0,0);}let s=&mut q.spacing;(s.left,s.first)=(left,first);
            if m&2!=0{s.right=right.clamp(0,28800);}if m&0x40!=0{s.before=before.clamp(0,31680);}if m&0x80!=0{s.after=after.clamp(0,31680);}if m&0x100!=0{s.line=match rule{0=>240,1=>360,2=>480,5=>(line*12).clamp(60,2400),_=>s.line};}
            if m&0x400!=0{q.heading=if (-10..=-2).contains(&style){(-style-1) as u8}else{0};}if m&0x20000!=0{q.keep=q.keep&!2|(e&2) as u8;}if m&0x40000!=0{q.keep=q.keep&!4|(e&4) as u8;}if m&0x80000!=0{q.page_break_before=e&8!=0;}}));}
    fn find(&self,r:Span,text:&[u16],down:bool,case:bool,whole:bool)->Option<(usize,usize)>{let n=self.s.len();if text.is_empty(){return None;}let low=|u:u16|if case{u}else{char::from_u32(u as u32).map_or(u,|c|{let mut l=c.to_lowercase();match(l.next(),l.next()){(Some(c),None) if (c as u32)<0x10000=>c as u32 as u16,_=>u}})};let want:Vec<u16>=text.iter().map(|u|low(*u)).collect();let m=want.len();let ok=|i:usize|i+m<=n&&self.s.units[i..i+m].iter().zip(&want).all(|(a,b)|low(*a)==*b)&&(!whole||(i==0||letter(self.s.units[i-1])!=2)&&(i+m>=n||letter(self.s.units[i+m])!=2));let lim=|v:i32|if v<0{n}else{(v as usize).min(n)};let (a,b)=(lim(r.min),lim(r.max));
        if down{(a..b.saturating_sub(m-1).max(a)).find(|i|ok(*i))}else{let (hi,lo)=(a.max(b),a.min(b));(lo..(hi+1).saturating_sub(m)).rev().find(|i|ok(*i))}.map(|i|(i,i+m))}
    /// The place in the text under a point of the window.
    pub fn from_point(&self,x:i32,y:i32)->Option<(usize,usize)>{let v=&self.view;if v.k<=0.0{return None;}let (page,l,t)=*v.sheets.iter().min_by_key(|(p,l,t)|{let s=self.pages.pages.get(*p).map_or(PageSetup::default(),|p|p.setup);let (r,b)=(l+(s.width as f32*v.k) as i32,t+(s.height as f32*v.k) as i32);let dx=(l-x).max(x-r).max(0) as i64;let dy=(t-y).max(y-b).max(0) as i64;dx*dx+dy*dy})?;Some((page,self.pages.hit(page,(x-l) as f32/v.k,(y-t) as f32/v.k)?))}
    /// Top left of the cursor at a place, and its height, in the window. None when its sheet is not on show.
    pub fn to_point(&self,at:usize)->Option<(i32,i32,i32)>{let (p,x,t,b)=self.pages.caret(at)?;let (_,l,s)=*self.view.sheets.iter().find(|v|v.0==p)?;let k=self.view.k;Some((l+(x*k).round() as i32,s+(t*k).round() as i32,((b-t)*k).round().max(2.0) as i32))}
}
// ---- reports to the editor
unsafe fn tell(h:HWND,changed:bool){unsafe{
    let Some(c)=core(h) else{return};if c.quiet>0{return;}let id=GetDlgCtrlID(h);let parent=GetParent(h);
    if changed{SendMessageW(parent,WM_COMMAND,(EN_CHANGE as usize)<<16|(id as usize&0xffff),h as isize);}
    let Some(c)=core(h) else{return};let (a,b)=c.range();let n=Note{head:windows_sys::Win32::UI::Controls::NMHDR{hwndFrom:h,idFrom:id as usize,code:0x702},range:Span{min:a as i32,max:b as i32},kind:0};SendMessageW(parent,WM_NOTIFY,id as usize,&n as *const _ as isize);InvalidateRect(h,null(),0);caret(h);crate::text_access::told(h,changed);
}}
/// Put the blinking cursor where the text is.
pub unsafe fn caret(h:HWND){unsafe{
    if GetFocus()!=h{return;}let Some(c)=core(h) else{return};if c.quiet==0{c.layout();}let at=if c.hidden||c.anchor!=c.active{None}else{c.to_point(c.active)};
    if c.caret{DestroyCaret();c.caret=false;}if let Some((x,y,high))=at{let w=(high/16).max(1);CreateCaret(h,null_mut(),w.max(2),high);SetCaretPos(x,y);ShowCaret(h);c.caret=true;ime(h,x,y);}
}}
#[link(name="imm32")]unsafe extern "system"{fn ImmGetContext(h:HWND)->*mut c_void;fn ImmReleaseContext(h:HWND,c:*mut c_void)->i32;fn ImmSetCompositionWindow(c:*mut c_void,f:*const Form)->i32;}
#[repr(C)]struct Form{style:u32,at:POINT,area:RECT}
/// Input for Asian languages appears at the cursor.
unsafe fn ime(h:HWND,x:i32,y:i32){unsafe{let c=ImmGetContext(h);if !c.is_null(){ImmSetCompositionWindow(c,&Form{style:2,at:POINT{x,y},area:std::mem::zeroed()});ImmReleaseContext(h,c);}}}
unsafe fn show(h:HWND){unsafe{if let Some(c)=core(h)&&c.quiet==0&&let Some(q)=c.host{(q.reveal)(h);}caret(h);}}
/// The document was changed from outside.
pub unsafe fn report(h:HWND){unsafe{edited(h);}}
/// Everything after an edit.
unsafe fn edited(h:HWND){unsafe{tell(h,true);show(h);}}
// ---- clipboard
unsafe fn put(format:u32,bytes:&[u8]){unsafe{let m=GlobalAlloc(GMEM_MOVEABLE,bytes.len().max(1));if m.is_null(){return;}let p=GlobalLock(m) as *mut u8;std::ptr::copy_nonoverlapping(bytes.as_ptr(),p,bytes.len());GlobalUnlock(m);if SetClipboardData(format,m as HANDLE).is_null(){GlobalFree(m);}}}
unsafe fn get(format:u32)->Option<Vec<u8>>{unsafe{let m=GetClipboardData(format);if m.is_null(){return None;}let n=GlobalSize(m as _);let p=GlobalLock(m as _) as *const u8;if p.is_null(){return None;}let v=std::slice::from_raw_parts(p,n).to_vec();GlobalUnlock(m as _);Some(v)}}
unsafe fn open(h:HWND)->bool{unsafe{for _ in 0..8{if OpenClipboard(h)!=0{return true;}windows_sys::Win32::System::Threading::Sleep(10);}false}}
fn rtf_format()->u32{unsafe{RegisterClipboardFormatW(wide("Rich Text Format").as_ptr())}}
/// Selected text as a document. A selection that cuts a table takes the words of it.
pub fn chosen(c:&Core)->Document{let (a,b)=c.range();let mut depth=0;let whole=c.s.units[a..b].iter().all(|u|{match *u{ROW=>depth+=1,ROW_END=>depth-=1,CELL if depth==0=>return false,_=>{}}depth>=0})&&depth==0&&!c.s.in_table(a)|| !c.s.units[a..b].iter().any(|u|frame(*u));if whole{let mut d=c.s.document_of(a..b);if b>a&&c.s.units[b-1]==PARA&&d.paragraphs.last().is_none_or(|p|!p.runs.is_empty()||b<c.s.len()){d.paragraphs.push(Default::default());}return d;}
    let mut s=Store::default();let units:Vec<u16>=c.s.units[a..b].iter().map(|u|if *u==CELL{9}else{*u}).filter(|u|!frame(*u)).collect();s.insert(0,&units,Style::default());s.document()}
unsafe fn copy(h:HWND)->bool{unsafe{let Some(c)=core(h) else{return false};let (a,b)=c.range();if a==b||!open(h){return false;}EmptyClipboard();let d=chosen(c);let mut text:Vec<u16>=vec![];for u in &c.s.units[a..b]{match *u{PARA=>text.extend([13,10]),LINE=>text.extend([13,10]),CELL=>text.push(9),ROW|ROW_END|OBJECT=>{},u=>text.push(u)}}text.push(0);
    put(13,std::slice::from_raw_parts(text.as_ptr() as *const u8,text.len()*2));let mut r=docx::to_rtf(&d);r.push(0);put(rtf_format(),&r);CloseClipboard();COPIED.with(|v|*v.borrow_mut()=Some((GetClipboardSequenceNumber(),d)));true}}
/// `plain` takes only the letters.
unsafe fn paste(h:HWND,plain:bool)->bool{unsafe{
    if !open(h){return false;}let own=COPIED.with(|v|v.borrow().as_ref().filter(|v|v.0==GetClipboardSequenceNumber()).map(|v|v.1.clone())).filter(|_|!plain);let rtf=if plain||own.is_some(){None}else{get(rtf_format())};let text=get(13);CloseClipboard();
    let host=core(h).and_then(|c|c.host);let d=own.or_else(||rtf.and_then(|b|host.and_then(|q|(q.from_rtf)(h,&b).ok())));let Some(c)=core(h) else{return false};
    if let Some(d)=d{c.insert(&d);}else if let Some(t)=text{let v:Vec<u16>=t.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).take_while(|u|*u!=0).collect();c.write(&v,false);}else{return false;}edited(h);true
}}
// ---- keyboard
unsafe fn down(k:u16)->bool{unsafe{GetKeyState(k as i32)<0}}
unsafe fn key(h:HWND,k:u16)->bool{unsafe{
    let (ctrl,shift)=(down(VK_CONTROL),down(VK_SHIFT));let Some(c)=core(h) else{return false};c.layout();let (a,b)=c.range();let goal=matches!(k,VK_UP|VK_DOWN|VK_PRIOR|VK_NEXT);if !goal{c.goal=None;}
    let to=match k{
        VK_LEFT=>if ctrl{c.jump(c.active,false)}else if a<b&&!shift{a}else{c.beside(c.active,false)},VK_RIGHT=>if ctrl{c.jump(c.active,true)}else if a<b&&!shift{b}else{c.beside(c.active,true)},
        VK_UP if !ctrl=>c.vertical(c.active,-1),VK_DOWN if !ctrl=>c.vertical(c.active,1),
        VK_UP=>{let q=c.s.para_at(c.active);if c.active>q.start{q.start}else{c.s.para_at(q.start.saturating_sub(1)).start}},VK_DOWN=>{let q=c.s.para_at(c.active);(q.end+1).min(c.s.len())},
        VK_HOME=>if ctrl{0}else{c.edge(c.active,false)},VK_END=>if ctrl{c.s.len()}else{c.edge(c.active,true)},
        VK_PRIOR|VK_NEXT=>{let by=if k==VK_NEXT{1}else{-1};let high=c.host.map_or(600,|q|(q.page)(h)) as f32/c.view.k.max(0.001);let mut at=c.active;let mut gone=0.0;let mut last=c.pages.caret(at);while gone<high{let n=c.vertical(at,by);if n==at{break;}let now=c.pages.caret(n);gone+=match(last,now){(Some(a),Some(b)) if a.0==b.0=>(b.2-a.2).abs(),_=>900.0};last=now;at=n;}at},
        VK_BACK=>{if a==b{let q=c.s.para_at(a);let f=c.s.format(q.end).clone();if a==q.start&&f.list!=ListKind::None{c.step(false,|c|c.s.reformat(a..a,end_list));edited(h);return true;}
                let from=if ctrl{c.jump(a,false)}else if a>0&&(0xdc00..0xe000).contains(&c.s.units[a-1]){a-2}else{a.saturating_sub(1)};if a==0{return true;}
                // The edge of a cell or table is not deleted, only crossed.
                if frame(c.s.units[a-1])||c.s.units[a-1]==PARA&&a>1&&frame(c.s.units[a-2]){let t=c.beside(a,false);if c.s.units[a-1]!=CELL&&c.s.units.get(a)!=Some(&CELL)&&!c.s.in_table(a){c.place(t,t);tell(h,false);show(h);}return true;}
                // A blank line before a table can go only as a whole.
                c.step(false,|c|{c.anchor=from.max(q.start.saturating_sub(1));c.active=a;c.clear();});}else{c.step(false,|c|c.clear());}edited(h);return true;},
        VK_DELETE if !shift=>{if a==b{if a>=c.s.len()||frame(c.s.units[a]){return true;}let to=if ctrl{c.jump(a,true).min(c.s.para_at(a).end.max(a+1))}else{c.beside(a,true).max(a+1)};c.step(false,|c|{c.anchor=a;c.active=to;c.clear();c.anchor=a.min(c.s.len());c.active=c.anchor;});}else{c.step(false,|c|c.clear());}edited(h);return true;},
        VK_DELETE=>{if copy(h)&&let Some(c)=core(h){c.step(false,|c|c.clear());edited(h);}return true;},VK_INSERT if ctrl=>{copy(h);return true;},VK_INSERT if shift=>{SendMessageW(h,WM_PASTE,0,0);return true;},
        VK_A if ctrl=>{let n=c.s.len();c.anchor=0;c.active=n;tell(h,false);caret(h);return true;},VK_C if ctrl=>{SendMessageW(h,WM_COPY,0,0);return true;},VK_X if ctrl=>{SendMessageW(h,WM_CUT,0,0);return true;},VK_V if ctrl=>{SendMessageW(h,WM_PASTE,0,0);return true;},VK_Z if ctrl=>{SendMessageW(h,if shift{U+84}else{0xc7},0,0);return true;},VK_Y if ctrl=>{SendMessageW(h,U+84,0,0);return true;},
        _=>return false};
    let from=if shift{c.anchor}else{to};let keep=c.goal;let (x,y)=(c.s.snug(from),c.s.snug(to));if (x,y)!=(c.anchor,c.active){c.next=None;c.s.seal();}c.anchor=x;c.active=y;c.goal=keep;tell(h,false);show(h);true
}}
/// Take a paragraph out of its list: one level up first, then out of it.
fn end_list(p:&mut docx::Paragraph){if p.level>0{let l=p.level-1;p.set_level(l);return;}let usual=p.list_level().map(|l|(l.left,l.first))==Some(p.indent());p.list=ListKind::None;p.num=None;if usual{p.spacing.left=0;p.spacing.first=0;}}
/// Another cell of the table around the cursor. None outside a table and past its last cell.
fn next_cell(c:&Core,on:bool)->Option<usize>{let at=c.active;if !c.s.in_table(at){return None;}let u=&c.s.units;if on{let end=(at..u.len()).find(|i|u[*i]==CELL)?;if u.get(end+1)==Some(&ROW_END){if u.get(end+3)==Some(&ROW){Some(end+5)}else{None}}else{Some(end+1)}}else{let start=u[..at].iter().rposition(|v|matches!(*v,CELL|ROW))?;if u[start]==ROW{if start>=2&&u[start-2]==ROW_END{let e=start-3;Some(u[..e].iter().rposition(|v|matches!(*v,CELL|ROW)).map_or(at,|i|if u[i]==ROW{i+2}else{i+1}))}else{Some(at)}}else{Some(u[..start].iter().rposition(|v|matches!(*v,CELL|ROW)).map_or(at,|i|if u[i]==ROW{i+2}else{i+1}))}}}
/// The cell that begins at a place.
fn cell_end(c:&Core,from:usize)->usize{(from..c.s.len()).find(|i|c.s.units[*i]==CELL).unwrap_or(from)}
unsafe fn typed(h:HWND,u:u16){unsafe{let Some(c)=core(h) else{return};let ctrl=down(VK_CONTROL)&&!down(VK_MENU);match u{
    9 if !ctrl=>{let back=down(VK_SHIFT);if c.s.in_table(c.active){match next_cell(c,!back){Some(p)=>{let e=cell_end(c,p);c.place(p,e);tell(h,false);show(h);}None=>{add_row(c);edited(h);}}}else{let (a,b)=c.range();let q=c.s.para_at(a);
        // At the beginning of an item, or over several, Tab moves them one level.
        if c.s.format(q.end).list!=ListKind::None&&(a==q.start||b>q.end){c.step(false,|c|c.s.reformat(a..b,|p|{let to=if back{p.level.saturating_sub(1)}else{(p.level+1).min(8)};p.set_level(to);}));}else if back{return;}else{c.write(&[9],true);}edited(h);}}
    13|10=>{let shift=down(VK_SHIFT);if shift{c.write(&[LINE],false);}else{let q=c.s.para_at(c.active);let f=c.s.format(q.end).clone();
        // Enter on an empty item ends the list; the line after a heading is plain text again.
        if q.is_empty()&&f.list!=ListKind::None&&c.anchor==c.active{c.step(false,|c|{let a=c.active;c.s.reformat(a..a,end_list);});}
        else{let end=c.active==q.end&&c.anchor==c.active&&!q.is_empty();let look=c.typing();c.write(&[PARA],false);if end&&f.heading>0{let a=c.active;c.step(false,|c|c.s.reformat(a..a,|p|{p.heading=0;p.spacing.before=0;p.spacing.after=0;p.keep=0;}));c.next=Some(Style::default());}else{c.next=Some(look);}}}edited(h);}
    0..=31|127=>{}
    _=>{if (0xd800..0xdc00).contains(&u){c.high=u;return;}let pair=[c.high,u];let t:&[u16]=if (0xdc00..0xe000).contains(&u)&&c.high!=0{&pair}else{&pair[1..]};let t=t.to_vec();c.write(&t,true);c.high=0;if u==32{c.s.seal();}edited(h);}
}}}
/// A new row below the last one, with the same cells.
fn add_row(c:&mut Core){let Some(start)=c.s.units[..c.active].iter().rposition(|u|*u==ROW) else{return};let end=c.s.row_end(start);let mut d=c.s.document_of(start..end);for t in &mut d.tables{for r in &mut t.rows{for q in &mut r.cells{q.paragraphs.truncate(1);for p in &mut q.paragraphs{for r in &mut p.runs{r.text.clear();}p.runs.retain(|r|r.style.image.is_none());p.runs.truncate(1);}q.look.down=0;}}}c.step(false,|c|{let (p,_)=c.s.piece(&d,true);c.s.put(end,p);c.anchor=end+2;c.active=end+2;});}
// ---- mouse
unsafe fn pressed(h:HWND,x:i32,y:i32,double:bool){unsafe{
    if GetFocus()!=h{SetFocus(h);}let Some(c)=core(h) else{return};c.layout();let Some((_,at))=c.from_point(x,y) else{return};let now=GetMessageTime() as u32;let near=(x-c.clicks.2).abs()<5&&(y-c.clicks.3).abs()<5;let count=if double{2}else if c.clicks.0==2&&near&&now.wrapping_sub(c.clicks.1)<GetDoubleClickTime(){3}else{1};c.clicks=(count,now,x,y);c.goal=None;
    let (a,b)=match count{2=>c.word(at),3=>{let q=c.s.para_at(at);(q.start,if c.s.units.get(q.end)==Some(&PARA){q.end+1}else{q.end})},_=>(at,at)};if count==1&&down(VK_SHIFT){let k=c.anchor;c.place(k,at);c.drag=Some((k,k,1));}else{c.place(a,b);c.drag=Some((a,b,count as u8));}c.mouse=None;SetCapture(h);SetTimer(h,TICK,40,None);tell(h,false);
}}
unsafe fn dragged(h:HWND,x:i32,y:i32){unsafe{let Some(c)=core(h) else{return};let Some((a,b,n))=c.drag else{return};let Some((_,at))=c.from_point(x,y) else{return};let (p,q)=match n{2=>c.word(at),3=>{let r=c.s.para_at(at);(r.start,(r.end+1).min(c.s.len()))},_=>(at,at)};let old=(c.anchor,c.active);if at<a{c.place(b,p);}else{c.place(a,q.max(b.min(q.max(b))));}if old!=(c.anchor,c.active){tell(h,false);}}}
unsafe extern "system" fn proc(h:HWND,m:u32,w:WPARAM,l:LPARAM)->LRESULT{unsafe{
    if m==WM_NCCREATE{SetWindowLongPtrW(h,0,Box::into_raw(Box::new(Core::default())) as isize);return DefWindowProcW(h,m,w,l);}
    let p=GetWindowLongPtrW(h,0) as *mut Core;if p.is_null(){return DefWindowProcW(h,m,w,l);}let c=&mut *p;let (x,y)=(l as i16 as i32,(l>>16) as i16 as i32);
    match m{
        WM_GETOBJECT=>crate::text_access::answer(h,w,l).unwrap_or_else(||DefWindowProcW(h,m,w,l)),
        WM_NCDESTROY=>{crate::text_access::closed(h);SetWindowLongPtrW(h,0,0);drop(Box::from_raw(p));DefWindowProcW(h,m,w,l)}
        WM_GETDLGCODE=>(DLGC_WANTALLKEYS|DLGC_WANTARROWS|DLGC_WANTCHARS) as isize,WM_ERASEBKGND=>1,
        WM_PAINT=>{let mut ps:PAINTSTRUCT=std::mem::zeroed();let dc=BeginPaint(h,&mut ps);if let Some(q)=c.host&&c.quiet==0{c.layout();(q.paint)(h,dc,ps.rcPaint);}EndPaint(h,&ps);0}
        WM_SETFOCUS=>{caret(h);0}WM_KILLFOCUS=>{if c.caret{DestroyCaret();c.caret=false;}c.s.seal();0}
        WM_SETREDRAW=>{if w==0{c.quiet+=1;}else{c.quiet=c.quiet.saturating_sub(1);if c.quiet==0{InvalidateRect(h,null(),0);caret(h);}}0}
        WM_KEYDOWN=>if key(h,w as u16){0}else{DefWindowProcW(h,m,w,l)},WM_CHAR=>{typed(h,w as u16);0}
        0x109=>{if w==0xffff{return 1;}let mut b=[0u16;2];if let Some(v)=char::from_u32(w as u32){for u in v.encode_utf16(&mut b).iter(){typed(h,*u);}}0}
        WM_LBUTTONDOWN|WM_LBUTTONDBLCLK=>{pressed(h,x,y,m==WM_LBUTTONDBLCLK);0}WM_MOUSEMOVE=>{if GetCapture()==h{c.mouse=Some((x,y));dragged(h,x,y);}0}
        WM_LBUTTONUP=>{if c.drag.take().is_some(){KillTimer(h,TICK);ReleaseCapture();}0}WM_CAPTURECHANGED=>{c.drag=None;KillTimer(h,TICK);0}
        WM_TIMER if w==TICK=>{if c.drag.is_some()&&let Some(q)=c.host&&let Some((x,y))=c.mouse{let p=POINT{x,y};let mut r:RECT=std::mem::zeroed();GetClientRect(h,&mut r);let by=if p.y<0{p.y}else if p.y>r.bottom{p.y-r.bottom}else{0};if by!=0{(q.scroll)(h,by.clamp(-160,160)/2);dragged(h,p.x,p.y.clamp(0,r.bottom-1));}}0}
        WM_MOUSEWHEEL|WM_CONTEXTMENU=>SendMessageW(GetParent(h),m,w,l),
        WM_COPY=>{copy(h);0}WM_CUT=>{if copy(h)&&let Some(c)=core(h){c.step(false,|c|c.clear());edited(h);}0}WM_CLEAR=>{c.step(false,|c|c.clear());edited(h);0}WM_PASTE=>{paste(h,false);0}
        WM_GETTEXTLENGTH=>c.s.len() as isize,WM_GETTEXT=>{if w==0{return 0;}let n=c.s.len().min(w-1);let o=std::slice::from_raw_parts_mut(l as *mut u16,n+1);o[..n].copy_from_slice(&c.s.units[..n]);o[n]=0;n as isize}
        WM_SETTEXT=>{let mut t=vec![];let mut q=l as *const u16;while !q.is_null()&&*q!=0{t.push(*q);q=q.add(1);}let base=c.base.clone();c.load(&Document::default());c.s=Store::default();c.s.insert(0,&t,base);c.s.forget();c.laid=None;edited(h);1}
        0xb0=>{let (a,b)=c.range();if w!=0{*(w as *mut u32)=a as u32;}if l!=0{*(l as *mut u32)=b as u32;}(a.min(65535)|b.min(65535)<<16) as isize}
        0xb1|0x437=>{let (a,b)=if m==0xb1{(w as i32,l as i32)}else{let r=*(l as *const Span);(r.min,r.max)};let n=c.s.len();let lim=|v:i32|if v<0{n}else{(v as usize).min(n)};let (a,b)=if a<0{(c.active,c.active)}else{(lim(a),lim(b))};let old=(c.anchor,c.active);
            // Exact places: the editor asks about marks as well.
            if (a,b)!=old{c.next=None;c.s.seal();}c.anchor=a;c.active=b;c.goal=None;if old!=(a,b){tell(h,false);}c.active as isize}
        0x434=>{let (a,b)=c.range();*(l as *mut Span)=Span{min:a as i32,max:b as i32};0}
        0xb7=>{show(h);0}0xb8=>c.modified as isize,0xb9=>{c.modified=w!=0;0}
        0xba=>{c.layout();c.pages.pages.iter().map(|p|p.lines.iter().filter(|l|!l.again).count()).sum::<usize>() as isize}
        0xbb=>{c.layout();let n=if w as isize== -1{line_of(c,c.active)}else{w};lines(c).nth(n).map_or(-1,|l|(l.para+l.row.units.start) as isize)}
        0x436|0xc9=>{c.layout();let at=if m==0xc9{w}else{l as usize};line_of(c,if at as isize== -1{c.active}else{at}) as isize}
        0xc2=>{let mut t=vec![];let mut q=l as *const u16;while !q.is_null()&&*q!=0{t.push(*q);q=q.add(1);}if t.is_empty()&&c.anchor==c.active{return 0;}c.write(&t,false);edited(h);0}
        0xc6=>c.s.can().0 as isize,0x455=>c.s.can().1 as isize,
        0xc7|0x454=>{let r=if m==0xc7{c.s.undo()}else{c.s.redo()};let Some((a,b))=r else{return 0};let n=c.s.len();c.anchor=a.min(n);c.active=b.min(n);c.next=None;c.modified=true;c.goal=None;c.stamp+=1;edited(h);1}
        0xcd=>{c.s.forget();0}0x452=>w as isize,0x435=>{c.limit=if l<=0{docx::MAX_TEXT}else{l as usize};0}0x445|0x443|0xb3|0xd3|0x448=>0,
        0x43f=>{c.hidden=w!=0;InvalidateRect(h,null(),0);caret(h);0}
        0x43a=>{let q=&mut *(l as *mut Chars);c.chars(q,w&1!=0);q.mask as isize}0x444=>{let old=c.s.version;c.set_chars(&*(l as *const Chars),w);if c.s.version!=old{edited(h);}else{tell(h,false);}1}
        0x43d=>{let q=&mut *(l as *mut Paras);c.paras(q);q.mask as isize}0x447=>{let old=c.s.version;c.set_paras(&*(l as *const Paras));if c.s.version!=old{edited(h);}else{tell(h,false);}1}
        0x45f=>c.s.len() as isize,
        0x45e=>{let g=&*(w as *const GetText);let (cb,flags)=(g.cb,g.flags);let from=if flags&2!=0{c.range()}else{(0,c.s.len())};let t=&c.s.units[from.0..from.1];let mut v:Vec<u16>=vec![];if flags&1!=0{for u in t{if *u==PARA{v.extend([13,10]);}else{v.push(*u);}}}else{v.extend(t);}let n=v.len().min((cb as usize/2).saturating_sub(1));let o=l as *mut u16;std::ptr::copy_nonoverlapping(v.as_ptr(),o,n);*o.add(n)=0;n as isize}
        0x44b=>{let q=&*(l as *const TextRange);let n=c.s.len();let a=(q.range.min.max(0) as usize).min(n);let b=if q.range.max<0{n}else{(q.range.max as usize).clamp(a,n)};std::ptr::copy_nonoverlapping(c.s.units[a..b].as_ptr(),q.text,b-a);*q.text.add(b-a)=0;(b-a) as isize}
        0x47c=>{let q=&mut *(l as *mut FindText);let mut t=vec![];let mut s=q.text;while !s.is_null()&&*s!=0{t.push(*s);s=s.add(1);}match c.find(q.range,&t,w&1!=0,w&4!=0,w&2!=0){Some((a,b))=>{q.result=Span{min:a as i32,max:b as i32};a as isize}None=>{q.result=Span{min:-1,max:-1};-1}}}
        0xd6=>{c.layout();let q=point(c,l.max(0) as usize);*(w as *mut POINT)=q;0}0xd7=>{c.layout();let q=*(l as *const POINT);c.from_point(q.x,q.y).map_or(0,|v|v.1 as isize)}
 // Rich text in and out, whole or as the selection.
        0x449=>{let q=&mut *(l as *mut Stream);let (cookie,call)=(q.cookie,q.call);let Some(f)=call else{return 0};let mut v=vec![];let mut b=[0u8;4096];loop{let mut n=0;if f(cookie,b.as_mut_ptr(),4096,&mut n)!=0||n<=0{break;}v.extend_from_slice(&b[..n as usize]);}
            let d=if w&2!=0{match c.host.map(|q|(q.from_rtf)(h,&v)){Some(Ok(d))=>d,_=>{q.error=1;return 0;}}}else{Document::from_text(&String::from_utf8_lossy(&v))};if w&0x8000!=0{c.insert(&d);}else{c.load(&d);}edited(h);v.len() as isize}
        0x44a=>{let q=&mut *(l as *mut Stream);let (cookie,call)=(q.cookie,q.call);let Some(f)=call else{return 0};let d=if w&0x8000!=0{chosen(c)}else{c.s.document()};let mut v=if w&2!=0{docx::to_rtf(&d)}else{String::from_utf16_lossy(&c.s.units).into_bytes()};let mut at=0;while at<v.len(){let mut n=0;if f(cookie,v[at..].as_mut_ptr(),(v.len()-at).min(4096) as i32,&mut n)!=0||n<=0{q.error=1;break;}at+=n as usize;}at as isize}
        // The zoom as a fraction. It is set by the page view.
        0x4e0=>{*(w as *mut u32)=(c.view.k*1500.0).round().max(1.0) as u32;*(l as *mut u32)=100;1}
        0x440=>{paste(h,w==13||w==1);0}0x432=>(IsClipboardFormatAvailable(13)!=0||IsClipboardFormatAvailable(rtf_format())!=0) as isize,
        _=>DefWindowProcW(h,m,w,l)
    }
}}
fn lines(c:&Core)->impl Iterator<Item=&text_pages::Line>{c.pages.pages.iter().flat_map(|p|p.lines.iter().filter(|l|!l.again))}
fn line_of(c:&Core,at:usize)->usize{let Some((p,k))=c.pages.find(at) else{return 0};c.pages.pages[..p].iter().map(|p|p.lines.iter().filter(|l|!l.again).count()).sum::<usize>()+c.pages.pages[p].lines[..k].iter().filter(|l|!l.again).count()}
/// Also for sheets out of view, so that they can be brought into it.
fn point(c:&Core,at:usize)->POINT{if let Some((x,y,_))=c.to_point(at.min(c.s.len())){return POINT{x,y};}POINT{x:-32000,y:-32000}}
pub unsafe fn attach(h:HWND,host:Host){unsafe{if let Some(c)=core(h){c.host=Some(host);}}}
pub unsafe fn create(parent:HWND,style:u32,id:usize)->HWND{unsafe{register();CreateWindowExW(0,wide(CLASS).as_ptr(),null(),style,0,0,200,300,parent,id as HMENU,GetModuleHandleW(null()),null())}}
#[cfg(test)]pub mod tests{use super::*;
pub unsafe fn made(t:&str)->HWND{unsafe{let h=create(null_mut(),WS_POPUP,0);let c=core(h).unwrap();c.load(&Document::from_text(t));c.layout();c.view=View{k:0.0666,sheets:(0..c.pages.pages.len()).map(|i|(i,0,i as i32*1200)).collect()};h}}
unsafe fn msg(h:HWND,m:u32,w:usize,l:isize)->isize{unsafe{SendMessageW(h,m,w,l)}}
unsafe fn text(h:HWND)->String{unsafe{String::from_utf16_lossy(&core(h).unwrap().s.units).replace('\r',"\n")}}
unsafe fn chars(h:HWND,t:&str){unsafe{for u in t.encode_utf16(){msg(h,WM_CHAR,u as usize,0);}}}
unsafe fn select(h:HWND,a:i32,b:i32){unsafe{let r=Span{min:a,max:b};msg(h,0x437,0,&r as *const _ as isize);}}
#[test]fn typing_deleting_and_taking_back(){unsafe{let h=made("Hello world");select(h,5,5);chars(h," big");assert_eq!(text(h),"Hello big world");key(h,VK_BACK);assert_eq!(text(h),"Hello bi world");msg(h,0xc7,0,0);assert_eq!(text(h),"Hello big world");while msg(h,0xc7,0,0)!=0{}assert_eq!(text(h),"Hello world");while msg(h,0x454,0,0)!=0{}assert_eq!(text(h),"Hello bi world");
    select(h,0,5);chars(h,"\u{1f600}");assert_eq!(text(h),"\u{1f600} bi world");key(h,VK_BACK);assert_eq!(text(h)," bi world");chars(h,"\r");assert_eq!(text(h),"\n bi world");key(h,VK_DELETE);assert_eq!(text(h),"\nbi world");DestroyWindow(h);}}
#[test]fn the_cursor_walks_through_text_and_tables(){unsafe{let h=made("One\nTwo\nThree");let c=core(h).unwrap();let mut d=c.s.document();d.tables.push(docx::Table::blank(1,2,2,6000));c.load(&d);let mut seen=vec![0];for _ in 0..60{let was=core(h).unwrap().active;key(h,VK_RIGHT);let now=core(h).unwrap().active;if now==was{break;}assert!(now>was);seen.push(now);}assert_eq!(*seen.last().unwrap(),core(h).unwrap().s.len());assert_eq!(seen.len(),4+4+4+6);
    for v in seen.iter().rev().skip(1){key(h,VK_LEFT);assert_eq!(core(h).unwrap().active,*v);}key(h,VK_DOWN);chars(h,"A\tB\tC\tD\tE");let t=core(h).unwrap().s.document();assert_eq!(t.tables[0].rows.len(),3,"Tab in the last cell adds a row");assert_eq!(t.tables[0].rows[2].cells[0].paragraphs[0].runs[0].text,"E");assert!(core(h).unwrap().s.sound());DestroyWindow(h);}}
#[test]fn formatting_answers_like_the_windows_control(){unsafe{let h=made("Hello world");let mut c:Chars=std::mem::zeroed();select(h,0,5);c.mask=1|0x8000_0000|0x4000_0000;c.effects=1;c.height=320;c.color=0x0000ff;msg(h,0x444,1,&c as *const _ as isize);msg(h,0x43a,1,&mut c as *mut _ as isize);assert_eq!((c.effects&1,c.height,c.color),(1,320,0xff));select(h,0,11);msg(h,0x43a,1,&mut c as *mut _ as isize);assert_eq!(c.mask&(1|0x8000_0000|2),2);let d=core(h).unwrap().s.document();assert_eq!((d.paragraphs[0].runs.len(),d.paragraphs[0].runs[0].style.color),(2,0xff0000));
    let mut p:Paras=std::mem::zeroed();p.mask=8|0x20|0x40;p.align=3;p.numbering=1;p.before=120;msg(h,0x447,0,&p as *const _ as isize);let d=core(h).unwrap().s.document();let q=&d.paragraphs[0];assert_eq!((q.align,q.list,q.spacing.before,q.spacing.left),(Align::Center,ListKind::Bullet,120,0));msg(h,0x43d,0,&mut p as *mut _ as isize);assert_eq!((p.start,p.offset,p.numbering),(360,360,1));select(h,0,0);key(h,VK_BACK);assert_eq!(core(h).unwrap().s.document().paragraphs[0].list,ListKind::None);DestroyWindow(h);}}
#[test]fn a_slow_click_selects_nothing(){unsafe{let h=made("One two three\nfour");let mut p:POINT=std::mem::zeroed();msg(h,0xd6,&mut p as *mut _ as usize,5);let l=((p.y+4) as isize)<<16|p.x as isize;msg(h,WM_LBUTTONDOWN,1,l);for _ in 0..5{msg(h,WM_TIMER,TICK,0);}msg(h,WM_LBUTTONUP,0,l);assert_eq!(core(h).unwrap().range(),(5,5));DestroyWindow(h);}}
#[test]fn words_are_found_and_clicked(){unsafe{let h=made("One two Two TWO");let t=wide("two");let mut f=FindText{range:Span{min:0,max:-1},text:t.as_ptr(),result:Span::default()};assert_eq!(msg(h,0x47c,1,&mut f as *mut _ as isize),4);f.range.min=5;assert_eq!(msg(h,0x47c,1,&mut f as *mut _ as isize),8);assert_eq!(msg(h,0x47c,1|4,&mut f as *mut _ as isize),-1);f.range=Span{min:15,max:0};assert_eq!(msg(h,0x47c,0,&mut f as *mut _ as isize),12);
    let mut p:POINT=std::mem::zeroed();msg(h,0xd6,&mut p as *mut _ as usize,6);p.y+=5;assert_eq!(msg(h,0xd7,0,&p as *const _ as isize),6);let c=core(h).unwrap();assert_eq!(c.word(5),(4,8));DestroyWindow(h);}}
#[test]fn parts_of_documents_go_in_anywhere(){for at in 0..=11{for d in [Document::from_text("x"),Document::from_text("x\ny"),Document{tables:vec![docx::Table::blank(0,1,2,4000)],paragraphs:vec![],..Default::default()},{let mut d=Document::from_text("a\nb");d.tables.push(docx::Table::blank(1,2,2,4000));d}]{let mut c=Core::default();c.load(&Document::from_text("Hello\nworld"));let had=c.s.document();c.anchor=at;c.active=at;c.insert(&d);assert!(c.s.sound(),"{at}");let now=c.s.document();assert_eq!(now.tables.len(),d.tables.len());let letters=|d:&Document|d.plain().replace('\n',"").len();assert_eq!(letters(&now),letters(&had)+letters(&d));c.s.undo();assert_eq!(c.s.document(),had);}}}
}

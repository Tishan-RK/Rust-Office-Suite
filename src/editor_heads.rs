//! Editing headers and footers on their page. The text of the document steps aside while its
//! page stays visible, pale, behind the header; everything else in the editor works as usual.
use super::*;
use crate::{docx::preserve::heads as model,text_control::{self as control,core},text_heads as strips,text_paint::{self,Look},text_pages::Page,text_store::Store};
use crate::docx::preserve::nest;use std::sync::Arc;
#[derive(Clone,Copy,PartialEq,Eq,Debug)]pub(super) enum Hd{Number,Linked,First,Even,Other,Prev,Next,Near,Clear,Close}
pub(super) struct Inner{store:Store,range:(i32,i32),setup:PageSetup,scroll:i32,/// Its page, its place among the six of a section, and the section.
    pub page:usize,slot:usize,section:usize,sections:usize,/// What it was when it was opened.
    base:Document,ghost:Page,total:usize,tab:usize,/// A table in a cell instead of a header: where its object is, and what it was.
    pub grid:Option<(usize,nest::Grid)>}
impl Inner{pub fn foot(&self)->bool{self.slot>=3}
    pub fn name(&self)->String{if self.grid.is_some(){return "Table in a cell".into();}let mut t=String::from(if self.foot(){"Footer"}else{"Header"});if self.sections>1{t+=&format!(" · Section {}",self.section+1);}t+=["", " · First page"," · Even pages"][self.slot%3];t}}
fn say(s:&mut State,t:&str)->bool{s.status=t.into();false}
/// The six places of every section, the last one at the end.
fn setups(s:&State)->Vec<PageSetup>{let mut v:Vec<PageSetup>=match &s.inner{Some(i)=>i.store.parts_of().into_iter().map(|p|p.1).collect(),None=>unsafe{core(s.edit)}.map(|c|c.s.parts_of().into_iter().map(|p|p.1).collect()).unwrap_or_default()};v.push(s.inner.as_ref().map_or(s.setup,|i|i.setup));v}
/// One plain line on all pages becomes what sections can name.
fn enrich(parts:&mut PageParts,v:&mut [PageSetup]){if parts.pool.is_empty(){let h=model::flat(parts);if h!=[0;6]{*parts=model::enriched(parts);}for p in v{p.heads=h;}}}
/// Sections from `from` on that show the same as it in this place.
fn run(v:&[PageSetup],from:usize,slot:usize)->std::ops::Range<usize>{let n=v[from].heads[slot];from..(from..v.len()).find(|i|v[*i].heads[slot]!=n).unwrap_or(v.len())}
/// Put a header into the document that owns it.
fn keep(i:&Inner,new:Document,parts:&mut PageParts,v:&mut [PageSetup]){enrich(parts,v);let k=v[i.section].heads[i.slot] as usize;if k>0{parts.pool[k-1]=Arc::new(new);}else{parts.pool.push(Arc::new(new));let n=parts.pool.len() as u16;for p in run(v,i.section,i.slot){v[p].heads[i.slot]=n;}}}
fn typed(s:&State,i:&Inner)->Option<Document>{let mut d=unsafe{core(s.edit)}?.s.document();d.parts=i.base.parts.clone();d.setup=i.base.setup;(d!=i.base).then_some(d)}
/// The whole document as it is now, also while a header is open.
pub(super) unsafe fn current(s:&State)->io::Result<Document>{unsafe{
    if let Some((i,(cp,g)))=s.inner.as_ref().and_then(|i|Some((i,i.grid?))){let mut st=i.store.clone();if let Some(img)=typed(s,i).and_then(|new|grid_image(&new,g.raw)){st.restyle(cp..cp+1,|x|x.image=Some(img.clone()));}let mut d=st.document();d.setup=i.setup;d.parts=s.parts.clone();return std::result::Result::Ok(d);}
    let Some(i)=&s.inner else{let mut d=extract(s.edit)?;d.setup=s.setup;d.parts=s.parts.clone();return std::result::Result::Ok(d);};
    let mut d=i.store.document();d.setup=i.setup;d.parts=s.parts.clone();if let Some(new)=typed(s,i){let mut v=setups(s);keep(i,new,&mut d.parts,&mut v);for (p,q) in d.paragraphs.iter_mut().filter_map(|p|p.section.as_mut()).chain(Some(&mut d.setup)).zip(v){*p=q;}}std::result::Result::Ok(d)
}}
/// Give the sections other setups; only for the text of the document itself.
fn put(s:&mut State,v:&[PageSetup]){let Some(c)=(unsafe{core(s.edit)}) else{return};c.layout();let n=c.sections.len();for (i,q) in v.iter().enumerate(){if i+1==n{s.setup=*q;}else if i+1<n&&c.sections[i].setup!=*q{c.set_part(i,|_|*q);}}s.pages.clear();}
/// Open the header or footer of a page.
pub(super) unsafe fn enter(hwnd:HWND,p:*mut State,page:usize,foot:bool)->bool{unsafe{
    if (*p).deck.is_some()||(*p).apart(){return false;}if (*p).inner.is_some(){leave(hwnd,p);}things::end_text(hwnd,&mut *p,true);let s=&mut *p;if s.parts.locked{return say(s,"The headers of this file cannot be shown. They are kept as they are.");}
    s.preview=false;s.pages.clear();ensure_pages(s);let mut v=setups(s);let mut parts=s.parts.clone();enrich(&mut parts,&mut v);let Some(c)=core(s.edit) else{return false};let total=c.pages.pages.len();let page=page.min(total-1);let ghost=c.pages.pages[page].clone();let section=ghost.section.min(v.len()-1);let slot=ghost.kind as usize+if foot{3}else{0};let q=v[section];
    let doc=match q.heads[slot]{0=>{let w=q.width-q.left-q.right;let mut d=Document::from_text("");d.paragraphs[0].tabs=vec![docx::Tab{at:w/2,kind:1,lead:0},docx::Tab{at:w,kind:2,lead:0}];d},n=>(*parts.pool[n as usize-1]).clone()};
    let mark=doc.parts.watermark.clone();let mut base=model::settled(&model::filled(&doc,strips::numbers(&ghost,total)));base.parts.watermark=mark;let r=selection(s.edit);
    s.loading=true;let store=c.exchange_text(Store::load(&base));c.foot=foot.then_some(q.down);s.inner=Some(Inner{store,range:(r.min,r.max),setup:s.setup,scroll:s.view.scroll,page,slot,section,sections:v.len(),base,ghost,total,tab:if s.tab==9{0}else{s.tab},grid:None});s.loading=false;
    s.setup=strips::paper(q,if foot{360}else{q.up});s.tab=9;s.parts_panel=false;s.search=false;s.link_panel=false;s.view.active=0;s.pages.clear();ensure_pages(s);layout(hwnd,s);let end=crate::text_control::core(s.edit).map_or(0,|c|c.s.para_at(0).end) as i32;select_range(s.edit,end,end);s.view.scroll=0;pages::place(hwnd,s);pages::show_cp(hwnd,s,end);SetFocus(s.edit);s.status="Double-click the page, or press Esc, to go back to the text.".into();InvalidateRect(hwnd,null(),0);true
}}
fn grid_image(d:&Document,raw:u64)->Option<docx::Image>{nest::object(nest::keep(d),raw).and_then(|o|crate::objects::image(o).ok())}
/// Work in the table that an object stands for, on its page. `at`: a point of the window for the cursor.
pub(super) unsafe fn enter_grid(hwnd:HWND,p:*mut State,cp:i32,at:Option<(i32,i32)>)->bool{unsafe{
    let s=&mut *p;if s.deck.is_some()||s.apart(){return false;}if s.inner.is_some(){return say(s,"This table can be changed once it stands in the text itself.");}things::end_text(hwnd,s,true);s.preview=false;ensure_pages(s);let Some(c)=core(s.edit) else{return false};
    let Some(g)=c.s.look(cp as usize).image.as_ref().and_then(nest::grid) else{return false};let Some(doc)=nest::doc(g.doc) else{return false};let Some((page,x,y))=pages::object_place(s,cp) else{return false};let Some((left,top,k))=pages::sheet_place(hwnd,s,page) else{return false};
    let base=model::settled(&doc);let ghost=c.pages.pages[page].clone();let total=c.pages.pages.len();let move_by=nest::shift(g.doc);let r=selection(s.edit);let q=ghost.setup;let section=ghost.section;
    s.loading=true;let store=c.exchange_text(Store::load(&base));c.spot=Some(((x-move_by.0).round() as i32,(y-move_by.1).round() as i32));s.inner=Some(Inner{store,range:(r.min,r.max),setup:s.setup,scroll:s.view.scroll,page,slot:0,section,sections:1,base,ghost,total,tab:if s.tab==7{s.things.back.unwrap_or(0)}else{s.tab},grid:Some((cp as usize,g))});s.loading=false;
    things::forget(s.edit);s.things=things::Things::default();if s.tab==7{s.tab=0;}s.setup=PageSetup{columns:1,start:0,heads:[0;6],first:false,border:false,..q};s.parts_panel=false;s.search=false;s.link_panel=false;s.view.active=0;s.pages.clear();ensure_pages(s);layout(hwnd,s);
    let c=core(s.edit).unwrap();let to=match at{Some((a,b))=>c.pages.hit(0,(a as f32-left)/k,(b as f32-top)/k).unwrap_or(0),None=>grid_ui::first_cell(&raw_units(s.edit).unwrap_or_default(),0).max(0) as usize} as i32;select_range(s.edit,to,to);
    s.view.scroll=0;if let Some(t)=pages::sheet_place(hwnd,s,0){s.view.scroll=(t.1-top).max(0.0) as i32;}pages::place(hwnd,s);pages::show_cp(hwnd,s,to);SetFocus(s.edit);s.status="Click outside the table, or press Esc, to go on with the text.".into();InvalidateRect(hwnd,null(),0);true
}}
/// A press beside the open table closes it.
pub(super) unsafe fn beside(hwnd:HWND,p:*mut State,x:i32,y:i32){unsafe{
    if (*p).inner.as_ref().is_none_or(|i|i.grid.is_none()){return;}let Some(c)=core((*p).edit) else{return};c.layout();let Some((_,l,t))=c.view.sheets.first().copied() else{return};let k=c.view.k;let (x,y)=((x-l) as f32/k,(y-t) as f32/k);let g=&c.pages.pages[0];
    let near=g.boxes.iter().any(|b|x>b.at[0]-90.0&&x<b.at[2]+90.0&&y>b.at[1]-60.0&&y<b.at[3]+60.0);if !near{leave(hwnd,p);}
}}
/// Put a new table into the cell with the cursor.
pub(super) unsafe fn add_grid(hwnd:HWND,p:*mut State,rows:u8,cols:u8)->io::Result<()>{unsafe{
    let s=&mut *p;if s.inner.is_some(){return Err(io::Error::other("Tables can be put into the cells of tables in the text."));}let c=core(s.edit).ok_or_else(||io::Error::other("The document is not ready."))?;let at=c.active;let mark=c.s.units[..at.min(c.s.len())].iter().rposition(|u|*u==65529).ok_or_else(||io::Error::other("Place the cursor in a cell."))?;
    let n=c.s.units[mark..at].iter().filter(|u|**u==7).count();let wide=c.s.row(mark).cells.get(n).map_or(3000,|c|c.0)-240;let o=nest::object(nest::keep(&nest::blank(rows,cols,wide.max(600))),0).ok_or_else(||io::Error::other("The table could not be made."))?;
    things::insert(hwnd,s,o)?;let cp=selection(s.edit).min;enter_grid(hwnd,p,cp,None);std::result::Result::Ok(())
}}
/// Back to the text of the document.
pub(super) unsafe fn leave(hwnd:HWND,p:*mut State){unsafe{
    if (*p).inner.is_none(){return;}things::end_text(hwnd,&mut *p,true);let s=&mut *p;let Some(i)=s.inner.take() else{return};let new=typed(s,&i);let Some(c)=core(s.edit) else{return};
    s.loading=true;let Inner{store,..}=i;let i=Inner{store:Store::default(),..i};c.exchange_text(store);c.foot=None;c.spot=None;s.setup=i.setup;s.loading=false;things::forget(s.edit);s.things=things::Things::default();
    if let Some((cp,g))=i.grid{if let Some(new)=new{s.pages.clear();ensure_pages(s);
        if new.tables.is_empty()&&new.paragraphs.iter().all(|p|p.runs.is_empty()){select_range(s.edit,cp as i32,cp as i32+1);send(s.edit,0xc2,1,wide("").as_ptr() as isize);}else if let Some(img)=grid_image(&new,g.raw){c.replace_object(cp,img);control::report(s.edit);}s.dirty=true;}}
    else if let Some(new)=new{let mut v=setups(s);let mut parts=std::mem::take(&mut s.parts);keep(&i,new,&mut parts,&mut v);s.parts=parts;put(s,&v);s.dirty=true;}
    s.pages.clear();ensure_pages(s);if i.grid.is_none(){s.tab=i.tab;}s.outline_dirty=true;s.status.clear();layout(hwnd,s);select_range(s.edit,i.range.0,i.range.1);s.view.active=i.page.min(s.pages.len()-1);s.view.scroll=i.scroll;pages::place(hwnd,s);count(s);SetFocus(s.edit);InvalidateRect(hwnd,null(),0);
}}
/// Change the setups or parts of the document with the header closed, then open it again.
unsafe fn behind(hwnd:HWND,p:*mut State,f:impl FnOnce(&mut PageParts,&mut Vec<PageSetup>)){unsafe{
    let Some((page,foot))=(*p).inner.as_ref().map(|i|(i.page,i.foot())) else{return};leave(hwnd,p);let s=&mut *p;let mut v=setups(s);let mut parts=s.parts.clone();enrich(&mut parts,&mut v);f(&mut parts,&mut v);s.parts=parts;put(s,&v);s.dirty=true;enter(hwnd,p,page,foot);
}}
pub(super) fn linked(s:&State)->bool{s.inner.as_ref().is_some_and(|i|{let v=setups(s);i.section>0&&v[i.section-1].heads[i.slot]==v[i.section].heads[i.slot]})}
pub(super) fn active(s:&State,c:Hd)->bool{match c{Hd::Linked=>linked(s),Hd::First=>s.inner.as_ref().is_some_and(|i|setups(s)[i.section].first),Hd::Even=>s.parts.even,_=>false}}
/// Commands that work inside a header; others go back to the text first.
pub(super) fn stays(c:Cmd)->bool{matches!(c,Cmd::Head(_)|Cmd::Para(_)|Cmd::Obj(_)|Cmd::Grid(_)|Cmd::Case|Cmd::DateTime|Cmd::Tick|Cmd::Form|Cmd::Bold|Cmd::Italic|Cmd::Underline|Cmd::Strike|Cmd::Font|Cmd::Size|Cmd::Color|Cmd::Left|Cmd::Center|Cmd::Right|Cmd::Justify|Cmd::Position|Cmd::Effects|Cmd::ClearFormat|Cmd::Painter|Cmd::List|Cmd::Indent|Cmd::Spacing|Cmd::Flow|Cmd::StylePick(_)|Cmd::StylePanel|Cmd::Undo|Cmd::Redo|Cmd::Cut|Cmd::Copy|Cmd::PasteText|Cmd::Picture|Cmd::Shape|Cmd::Chart|Cmd::Diagram|Cmd::TextBox|Cmd::Table|Cmd::Symbol|Cmd::Equation|Cmd::Tab(_)|Cmd::ToolsLeft|Cmd::ToolsRight|Cmd::ZoomIn|Cmd::ZoomOut|Cmd::ZoomMenu|Cmd::Ruler|Cmd::Min|Cmd::Max|Cmd::FullScreen)}
pub(super) fn body_only(c:Cmd)->bool{matches!(c,Cmd::PageBreak|Cmd::BlankPage|Cmd::Breaks|Cmd::Contents|Cmd::Note|Cmd::Citation|Cmd::Caption|Cmd::Comment)}
/// A watermark lives in the headers, so every page has to have one.
pub(super) fn watermark(s:&mut State,text:&str){let mut v=setups(s);let mut parts=std::mem::take(&mut s.parts);for i in 0..v.len(){for k in 0..3{if v[i].heads[k]==0&&!text.is_empty()&&(k==0||k==1&&v[i].first||k==2&&parts.even){v[i].heads[k]=match i.checked_sub(1).map(|j|v[j].heads[k]){Some(n) if n>0=>n,_=>{parts.pool.push(Arc::new(Document::from_text("")));parts.pool.len() as u16}};}}}
    let used:std::collections::HashSet<u16>=v.iter().flat_map(|q|q.heads[..3].to_vec()).collect();for (i,d) in parts.pool.iter_mut().enumerate(){if used.contains(&(i as u16+1))&&d.parts.watermark!=text{Arc::make_mut(d).parts.watermark=text.into();}}s.parts=parts;put(s,&v);}
fn cm(v:i32)->String{let t=format!("{:.2}",v as f64/567.0);t.trim_end_matches('0').trim_end_matches('.').into()}
pub(super) unsafe fn act(hwnd:HWND,p:*mut State,c:Hd){unsafe{
    if c==Hd::Close{leave(hwnd,p);return;}let Some((page,slot,section))=(*p).inner.as_ref().map(|i|(i.page,i.slot,i.section)) else{return};let foot=slot>=3;
    match c{
        Hd::Other=>{enter(hwnd,p,page,!foot);}
        Hd::Prev|Hd::Next=>{let next=c==Hd::Next;leave(hwnd,p);let to=core((*p).edit).and_then(|c|{let l=&c.pages.pages;let own=(l.get(page)?.section,l[page].kind);let differs=|i:&usize|(l[*i].section,l[*i].kind)!=own;if next{(page+1..l.len()).find(differs)}else{(0..page).rev().find(differs)}});enter(hwnd,p,to.unwrap_or(page),foot);if to.is_none(){(*p).status="There is no other header in this direction.".into();}}
        Hd::Linked=>{if section==0{(*p).status="This is the first section.".into();return;}behind(hwnd,p,|parts,v|{let same=v[section-1].heads[slot];let all=run(v,section,slot);
            let n=if same!=v[section].heads[slot]{same}else{let d=if same==0{Arc::new(Document::from_text(""))}else{parts.pool[same as usize-1].clone()};parts.pool.push(Arc::new((*d).clone()));parts.pool.len() as u16};for i in all{v[i].heads[slot]=n;}});(*p).status=if linked(&*p){"Shows the same as the section before."}else{"This section now has its own."}.into();}
        Hd::First=>behind(hwnd,p,|_,v|v[section].first=!v[section].first),
        Hd::Even=>behind(hwnd,p,|parts,_|parts.even=!parts.even),
        Hd::Near=>{let q=(*p).inner.as_ref().map(|i|i.ghost.setup).unwrap_or_default();let now=if foot{q.down}else{q.up};if let Some(v)=forms::ask(hwnd,"Distance from the edge","",&[forms::Field::Line("Centimetres",cm(now))]){match v[0].trim().trim_end_matches("cm").trim().replace(',',".").parse::<f64>().ok().map(|x|(x*567.0).round() as i32).filter(|x|(0..=5760).contains(x)){Some(x)=>behind(hwnd,p,|_,v|if foot{v[section].down=x}else{v[section].up=x}),None=>(*p).status="Enter a distance between 0 and 10 cm.".into()}}}
        Hd::Clear=>{let s=&mut *p;let n=pages::text_length(s.edit);select_range(s.edit,0,n);send(s.edit,0xc2,1,wide("").as_ptr() as isize);s.dirty=true;}
        Hd::Number=>{let Some(n)=popup(hwnd,&["Page number","Page X of Y","Number of pages","Section number","Start at...","Go on from the section before","1, 2, 3","i, ii, iii","I, II, III","a, b, c","A, B, C"]) else{return};
            match n{0..=3=>{let s=&mut *p;let look=core(s.edit).map(|c|c.typing()).unwrap_or_default();let look=Style{field:None,image:None,..look};let word=|t:&str|Run{text:t.into(),style:look.clone()};let field=|k:&str|model::number_run(k,&look,fields::next_id());let runs=match n{0=>vec![field("PAGE")],1=>vec![word("Page "),field("PAGE"),word(" of "),field("NUMPAGES")],2=>vec![field("NUMPAGES")],_=>vec![field("SECTION")]};
                    let i=s.inner.as_ref().unwrap();let d=model::filled(&Document{paragraphs:vec![Paragraph{runs,..Paragraph::default()}],..Document::default()},strips::numbers(&i.ghost,i.total));if let Err(e)=insert_doc(s.edit,&d){s.status=e.to_string();}s.dirty=true;}
                4=>{let now=(*p).inner.as_ref().map_or(1,|i|i.ghost.number);if let Some(v)=forms::ask(hwnd,"Page numbers start at","",&[forms::Field::Line("Number",now.to_string())]){match v[0].trim().parse::<i32>().ok().filter(|v|(0..=32767).contains(v)){Some(x)=>behind(hwnd,p,|_,v|v[section].number=x),None=>(*p).status="Enter a whole number.".into()}}}
                5=>behind(hwnd,p,|_,v|v[section].number=-1),_=>behind(hwnd,p,|_,v|v[section].form=n as u8-6)}}
        Hd::Close=>{}
    }
}}
/// A double click opens the header under it, or goes back to the text.
pub(super) unsafe fn double(hwnd:HWND,p:*mut State,x:i32,y:i32)->bool{unsafe{
    let s=&mut *p;if s.deck.is_some()||s.apart()||s.things.pick.is_some(){return false;}let Some(c)=core(s.edit) else{return false};c.layout();let k=c.view.k;let Some((n,yy))=c.view.sheets.iter().find_map(|(i,l,t)|{let q=c.pages.pages.get(*i)?.setup;let (w,h)=((q.width as f32*k) as i32,(q.height as f32*k) as i32);(x>=*l&&x<l+w&&y>=*t&&y<t+h).then(||(*i,(y-t) as f32/k))}) else{return false};
    if let Some(i)=&s.inner{if i.grid.is_some(){return false;}let (a,b)=i.ghost.area;let own=strips::extent(&c.pages.pages[0]);let out=if i.foot(){yy<own.0.min(b)-60.0}else{yy>own.1.max(a)+60.0};if out{leave(hwnd,p);}return out;}
    let (a,b)=c.pages.pages[n].area;if yy<a-20.0{enter(hwnd,p,n,false);true}else if yy>b+20.0{enter(hwnd,p,n,true);true}else{false}
}}
/// The page behind an open header, and the header on it.
pub(super) unsafe fn sheet(dc:HDC,s:&State,x:i32,y:i32,k:f32,look:&Look){unsafe{
    let (Some(i),Some(c))=(&s.inner,core(s.edit)) else{return};let q=i.ghost.setup;let (w,h)=((q.width as f32*k).round() as i32,(q.height as f32*k).round() as i32);let (fx,fy)=(x as f32,y as f32);
    if let Some((cp,_))=i.grid{let mut parts=s.parts.clone();if parts.pool.is_empty(){parts=model::enriched(&parts);}
        control::with_shaper(|f|text_paint::page(dc,&i.store,f,&i.ghost,fx,fy,k,&Look{skip:vec![cp],number:Some(i.page+1),..Look::default()}));strips::draw(dc,&parts,&i.ghost,i.total,fx,fy,k,&Look::default(),None);
        let b=c.pages.pages[0].boxes.iter().fold([f32::MAX,f32::MAX,0.0f32,0.0f32],|a,b|[a[0].min(b.at[0]),a[1].min(b.at[1]),a[2].max(b.at[2]),a[3].max(b.at[3])]);if b[2]>0.0{let u=(GetDeviceCaps(dc,LOGPIXELSX as i32)/96).max(1);let mut r=RECT{left:(fx+b[0]*k) as i32,top:(fy+b[1]*k) as i32,right:(fx+b[2]*k) as i32+u,bottom:(fy+b[3]*k) as i32+u};let paper=CreateSolidBrush(0xffffff);FillRect(dc,&r,paper);DeleteObject(paper);
            let ink=CreateSolidBrush(rgb(0x1f5fbf));for _ in 0..2*u{r=RECT{left:r.left-1,top:r.top-1,right:r.right+1,bottom:r.bottom+1};FrameRect(dc,&r,ink);}DeleteObject(ink);}
        control::with_shaper(|f|text_paint::page(dc,&c.s,f,&c.pages.pages[0],fx,fy,k,look));return;}
    control::with_shaper(|f|text_paint::page(dc,&i.store,f,&i.ghost,fx,fy,k,&Look::default()));let mut parts=s.parts.clone();if parts.pool.is_empty(){parts=model::enriched(&parts);}strips::draw(dc,&parts,&i.ghost,i.total,fx,fy,k,&Look::default(),Some(i.foot()));
    let one=CreateCompatibleDC(dc);let bmp=CreateCompatibleBitmap(dc,1,1);let old=SelectObject(one,bmp);SetPixel(one,0,0,0xffffff);GdiAlphaBlend(dc,x,y,w,h,one,0,0,1,1,BLENDFUNCTION{BlendOp:0,BlendFlags:0,SourceConstantAlpha:150,AlphaFormat:0});SelectObject(one,old);DeleteObject(bmp);DeleteDC(one);
    // A dashed line between header and text, with a name on it.
    let own=strips::extent(&c.pages.pages[0]);let line=y+((if i.foot(){own.0.min(i.ghost.area.1)-40.0}else{own.1.max(i.ghost.area.0)+40.0})*k) as i32;let ink=rgb(0x1f5fbf);let brush=CreateSolidBrush(ink);let u=(GetDeviceCaps(dc,LOGPIXELSX as i32)/96).max(1);let mut a=x;while a<x+w{FillRect(dc,&RECT{left:a,top:line,right:(a+6*u).min(x+w),bottom:line+u},brush);a+=10*u;}
    let font=CreateFontW(-(11*u),0,0,0,600,0,0,0,1,0,0,5,0,wide("Segoe UI").as_ptr());let before=SelectObject(dc,font);let name=wide(&i.name());let mut size:SIZE=std::mem::zeroed();GetTextExtentPoint32W(dc,name.as_ptr(),name.len() as i32-1,&mut size);let left=x+w-size.cx-24*u;let mut r=RECT{left,top:if i.foot(){line-20*u}else{line+u},right:left+size.cx+16*u,bottom:if i.foot(){line}else{line+21*u}};
    FillRect(dc,&r,brush);let bk=SetBkMode(dc,TRANSPARENT as i32);let col=SetTextColor(dc,0xffffff);DrawTextW(dc,name.as_ptr(),name.len() as i32-1,&mut r,DT_CENTER|DT_VCENTER|DT_SINGLELINE|DT_NOPREFIX);SetTextColor(dc,col);SetBkMode(dc,bk);SelectObject(dc,before);DeleteObject(font);DeleteObject(brush);
    control::with_shaper(|f|text_paint::page(dc,&c.s,f,&c.pages.pages[0],fx,fy,k,look));
}}
#[cfg(test)]mod tests{use super::*;
unsafe fn open()->(HWND,*mut State){unsafe{SetKeyboardState([0u8;256].as_ptr());let h=create(null_mut(),false,None,false);(h,GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State)}}
unsafe fn done(h:HWND,p:*mut State){unsafe{dropdown::CHOICES.with(|c|*c.borrow_mut()=None);forms::WORDS.with(|w|*w.borrow_mut()=None);(*p).dirty=false;DestroyWindow(h);}}
fn pick(v:&[usize]){dropdown::CHOICES.with(|c|*c.borrow_mut()=Some(v.iter().copied().collect()));}
unsafe fn write(s:&State,t:&str){unsafe{send(s.edit,0xc2,1,wide(t).as_ptr() as isize);}}
/// What each page shows above and below its text.
unsafe fn pages_of(s:&State)->Vec<(String,String)>{unsafe{let c=core(s.edit).unwrap();c.set_parts(&s.parts);c.layout();let n=c.pages.pages.len();c.pages.pages.iter().map(|p|{let t=|foot|strips::shown(&c.parts,&p.setup,p.kind,foot).map_or(String::new(),|d|strips::strip(d,p.setup,foot,strips::numbers(p,n)).s.document().plain());(t(false),t(true))}).collect()}}
unsafe fn ink(s:&State,page:usize,top:bool)->usize{unsafe{let dc=GetDC(null_mut());let v=complete_pages(s.edit,dc,s.setup).unwrap();let i=rendered_page(s.edit,dc,s.setup,&v[page..page+1],&s.parts,page+1,v.len()).unwrap();ReleaseDC(null_mut(),dc);let w=i.width as usize*4;let h=i.height as usize;let r=if top{0..h*1300/16838}else{h*15400/16838..h};i.bgra[r.start*w..r.end*w].chunks_exact(4).filter(|p|p[0]<140&&p[1]<140).count()}}
#[test]fn headers_are_written_on_the_page(){unsafe{
    let (h,p)=open();let s=&mut *p;let mut d=Document::from_text("First page\nSecond page\nThird page\nWide page");for i in 1..3{d.paragraphs[i].page_break_before=true;}d.paragraphs[2].section=Some(PageSetup::default());load_document(s.edit,&d).unwrap();s.pages.clear();ensure_pages(s);assert_eq!(s.pages.len(),4);
    let body=extract(s.edit).unwrap();select_range(s.edit,3,3);command(h,p,Cmd::Header);assert!((*p).inner.is_some()&&(*p).tab==9);write(&*p,"Report\tpage ");pick(&[0]);command(h,p,Cmd::Head(Hd::Number));
    // Something else goes back to the text first, and the text is as it was.
    let whole=current(&*p).unwrap();assert_eq!(whole.paragraphs.len(),4);assert_eq!(whole.parts.pool.len(),1);command(h,p,Cmd::Across);command(h,p,Cmd::Across);let s=&mut *p;assert!(s.inner.is_none()&&s.tab==0&&s.dirty);let now=extract(s.edit).unwrap();assert_eq!(now.plain(),body.plain());assert_eq!(selection(s.edit).min,3);
    assert_eq!(pages_of(s).into_iter().map(|p|p.0).collect::<Vec<_>>(),["Report\tpage 1","Report\tpage 2","Report\tpage 3","Report\tpage 4"]);assert!(ink(s,1,true)>30);assert_eq!(ink(s,1,false),0);
    // The second section gets a footer and a header of its own, and its first page another.
    select_range(s.edit,pages::text_length(s.edit),pages::text_length(s.edit));pages::sync(h,s,false);command(h,p,Cmd::Header);assert_eq!((*p).inner.as_ref().unwrap().name(),"Header · Section 2");assert!(linked(&*p));command(h,p,Cmd::Head(Hd::Linked));assert!(!linked(&*p));
    let n=pages::text_length((*p).edit);select_range((*p).edit,0,n);write(&*p,"Appendix");command(h,p,Cmd::Head(Hd::Other));assert!((*p).inner.as_ref().unwrap().foot());assert!(linked(&*p),"both have none");command(h,p,Cmd::Head(Hd::Linked));write(&*p,"Below");pick(&[7]);command(h,p,Cmd::Head(Hd::Number));forms::WORDS.with(|w|*w.borrow_mut()=Some([vec![Some("9".to_owned())]].into()));pick(&[4]);command(h,p,Cmd::Head(Hd::Number));
    pick(&[1]);let e=(*p).edit;let n=pages::text_length(e);select_range(e,n,n);write(&*p," ");command(h,p,Cmd::Head(Hd::Number));command(h,p,Cmd::Head(Hd::Close));
    let list=pages_of(&*p);assert_eq!(list[2],("Report\tpage 3".into(),"".into()));assert_eq!(list[3],("Appendix".into(),"Below Page ix of 4".into()));
    // A first page without a header, and other even pages.
    select_range((*p).edit,0,0);pages::sync(h,&mut *p,false);command(h,p,Cmd::Header);command(h,p,Cmd::Head(Hd::First));assert_eq!((*p).inner.as_ref().unwrap().name(),"Header · Section 1 · First page");command(h,p,Cmd::Head(Hd::Even));command(h,p,Cmd::Head(Hd::Next));assert_eq!((*p).inner.as_ref().unwrap().name(),"Header · Section 1 · Even pages");write(&*p,"Even");SendMessageW((*p).edit,WM_KEYDOWN,VK_ESCAPE as usize,1);assert!((*p).inner.is_none());
    let list=pages_of(&*p);assert_eq!(list.iter().map(|v|v.0.as_str()).collect::<Vec<_>>(),["","Even","Report\tpage 3","Appendix"]);
    // Saved and opened again it is the same.
    let (b,_)=docx_output(&mut *p).unwrap();if let Some(o)=std::env::var_os("OFFICE_DUMP"){fs::write(Path::new(&o).join("heads-page.docx"),&b).unwrap();}let file=std::env::temp_dir().join(format!("office-heads-{}.docx",std::process::id()));fs::write(&file,&b).unwrap();open_input(&mut *p,&file).unwrap();ensure_pages(&mut *p);fs::remove_file(&file).unwrap();assert_eq!(pages_of(&*p),list);done(h,p);
}}
#[test]fn watermarks_and_letters_reach_rich_headers(){unsafe{
    let (h,p)=open();let s=&mut *p;load_document(s.edit,&Document::from_text("Dear {{Name}}")).unwrap();s.pages.clear();ensure_pages(s);command(h,p,Cmd::Header);write(&*p,"For {{Name}}");command(h,p,Cmd::Head(Hd::First));command(h,p,Cmd::Head(Hd::Close));
    pick(&[1]);command(h,p,Cmd::Watermark);let mark=|s:&State|{let c=core(s.edit).unwrap();c.set_parts(&s.parts);c.layout();strips::mark(&c.parts,&c.pages.pages[0]).to_owned()};assert_eq!(mark(&*p),"DRAFT");let (b,_)=docx_output(&mut *p).unwrap();let d=docx::preserve::open(&b).unwrap().document;assert!(d.parts.pool.iter().all(|d|d.parts.watermark=="DRAFT"));
    let one=advanced::merge(&current(&*p).unwrap(),&["Name".into()],&["Ann".into()]).unwrap();assert_eq!(one.plain(),"Dear Ann");assert!(one.parts.pool.iter().any(|d|d.plain()=="For Ann"));pick(&[0]);command(h,p,Cmd::Watermark);assert_eq!(mark(&*p),"");done(h,p);
}}
#[test]fn a_table_goes_into_a_cell(){unsafe{
    let (h,p)=open();let s=&mut *p;load_document(s.edit,&Document::from_text("Before\nAfter")).unwrap();select_range(s.edit,7,7);insert_table(s.edit,2,2,9000).unwrap();s.pages.clear();ensure_pages(s);let at=grid_ui::first_cell(&raw_units(s.edit).unwrap(),7);select_range(s.edit,at,at);write(&*p,"Cell");pages::sync(h,&mut *p,false);things::refresh(h,&mut *p);assert!((*p).things.table);
    add_grid(h,p,2,3).unwrap();assert!((*p).inner.as_ref().is_some_and(|i|i.grid.is_some()));write(&*p,"inner words");let words=|d:&Document|{let g=nest::grid(d.tables[0].rows[0].cells[0].paragraphs.iter().flat_map(|p|&p.runs).find_map(|r|r.style.image.as_ref()).unwrap()).unwrap();let d=nest::doc(g.doc).unwrap();(d.tables[0].rows.len(),d.tables[0].rows[0].cells.len(),d.tables[0].rows[0].cells[0].paragraphs[0].runs.iter().map(|r|r.text.as_str()).collect::<String>())};
    let want=(2,3,"inner words".to_owned());assert_eq!(words(&current(&*p).unwrap()),want,"saved while it is open");assert!(ink(&*p,0,false)==0);SendMessageW((*p).edit,WM_KEYDOWN,VK_ESCAPE as usize,1);let s=&mut *p;assert!(s.inner.is_none()&&s.dirty);let d=extract(s.edit).unwrap();assert_eq!(words(&d),want);assert_eq!((d.tables.len(),d.plain().contains("After")),(1,true));
    // A click goes into it, one beside it comes out again, and one step back takes the change away.
    let cp=raw_units(s.edit).unwrap().iter().position(|u|*u==65532).unwrap() as i32;things::refresh(h,s);let (n,x,y)=pages::object_place(s,cp).unwrap();let (l,t,k)=pages::sheet_place(h,s,n).unwrap();assert!(things::press(h,p,(l+(x+300.0)*k) as i32,(t+(y+150.0)*k) as i32));assert!((*p).inner.is_some());let e=(*p).edit;write(&*p,"X");let v=core(e).unwrap().view.sheets[0];beside(h,p,v.1+((x+900.0)*k) as i32,v.2+((y+200.0)*k) as i32);assert!((*p).inner.is_some());beside(h,p,v.1+40,v.2+40);assert!((*p).inner.is_none());
    assert!(words(&extract(e).unwrap()).2.contains('X'));send(e,EM_UNDO,0,0);assert_eq!(words(&extract(e).unwrap()),want);let (b,_)=docx_output(&mut *p).unwrap();assert_eq!(words(&docx::preserve::open(&b).unwrap().document),want);if let Some(o)=std::env::var_os("OFFICE_DUMP"){fs::write(Path::new(&o).join("cell-table.docx"),&b).unwrap();}done(h,p);
}}
#[test]fn a_double_click_opens_and_closes_them(){unsafe{
    let (h,p)=open();let s=&mut *p;load_document(s.edit,&Document::from_text("Some text")).unwrap();s.pages.clear();ensure_pages(s);pages::place(h,s);let k=core(s.edit).unwrap().view.k;let at=|s:&State,y:f32|{let v=core(s.edit).unwrap().view.sheets[0];((v.1 as f32+3000.0*k) as isize&0xffff)|(((v.2 as f32+y*k) as isize)<<16)};
    let q=at(s,1600.0);SendMessageW(s.edit,WM_LBUTTONDBLCLK,1,q);assert!((*p).inner.is_none());let q=at(&*p,600.0);SendMessageW((*p).edit,WM_LBUTTONDBLCLK,1,q);assert!((*p).inner.is_some());
    // Tall headers push the text down; the page shows it behind them.
    write(&*p,"One\rTwo\rThree\rFour\rFive\rSix\rSeven");let q=at(&*p,6000.0);SendMessageW((*p).edit,WM_LBUTTONDBLCLK,1,q);let s=&mut *p;assert!(s.inner.is_none());let c=core(s.edit).unwrap();let l=&c.pages.pages[0].lines[0];assert!(l.top>1900.0,"{}",l.top);
    // Closing without a change leaves everything alone.
    s.dirty=false;let was=s.parts.clone();command(h,p,Cmd::Footer);command(h,p,Cmd::Head(Hd::Close));assert_eq!((*p).parts,was);assert!(!(*p).dirty);
    // Footers grow upwards.
    command(h,p,Cmd::Footer);assert!((*p).inner.is_some(),"{}",(*p).status);write(&*p,"A\rB\rC");let c=core((*p).edit).unwrap();c.layout();let (a,b)=strips::extent(&c.pages.pages[0]);assert!((b-(16838.0-360.0)).abs()<3.0,"{a} {b}");command(h,p,Cmd::Head(Hd::Close));assert_eq!(pages_of(&*p)[0].1,"A\nB\nC");done(h,p);
}}
}

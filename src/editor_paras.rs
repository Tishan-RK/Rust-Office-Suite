//! Lists, tab stops, borders and shading of paragraphs.
use super::*;
use crate::docx::{lists,Band,Tab};
#[derive(Clone,Copy,PartialEq,Eq,Debug)]pub(super) enum Pa{Tabs,Lines,Fill}
/// Change every paragraph that has a part in the selection.
pub(super) unsafe fn each(s:&mut State,f:impl Fn(&mut Paragraph)){unsafe{let Some(c)=crate::text_control::core(s.edit) else{return};let (a,b)=c.range();c.step(false,|c|c.s.reformat(a..b,&f));crate::text_control::report(s.edit);s.dirty=true;}}
/// The paragraph with the cursor.
pub(super) fn now(s:&State)->Paragraph{unsafe{crate::text_control::core(s.edit)}.map(|c|{let a=c.range().0;(**c.s.format(c.s.para_at(a).end)).clone()}).unwrap_or_default()}
pub(super) const LISTS:[&str;6]=["One level deeper · Tab","One level up · Shift+Tab","Start again at 1","Continue the list before","Start at another number...","More list styles..."];
/// Bullets, numbers and lists with levels.
pub(super) unsafe fn list(hwnd:HWND,p:*mut State)->io::Result<()>{unsafe{
    let s=&mut *p;let q=now(s);let on=q.list!=ListKind::None;let mut cur=pf();send(s.edit,EM_GETPARAFORMAT,0,&mut cur as *mut _ as isize);let Some(n)=dropdown::list_gallery(hwnd,&cur,&LISTS) else{return std::result::Result::Ok(())};let s=&mut *p;let none=||io::Error::other("Place the cursor in a list first.");
    match n{
        0..=2=>{let mut f=pf();f.mask=0x20;f.numbering=[1,2,0][n];send(s.edit,EM_SETPARAFORMAT,0,&f as *const _ as isize);s.dirty=true;}
        3|4=>{if !on{return Err(none());}each(s,|p|{let to=if n==3{(p.level+1).min(8)}else{p.level.saturating_sub(1)};p.set_level(to);});}
        5=>restart(s,1)?,
        6=>{let c=crate::text_control::core(s.edit).ok_or_else(none)?;let at=c.s.para_at(c.range().0);let mut i=at.start;let mut before=None;while i>0{let q=c.s.para_at(i-1);let f=c.s.format(q.end);if f.list==ListKind::Decimal&&f.num!=now(s).num{before=Some(f.clone());break;}if q.start==0{break;}i=q.start;}
            let before=before.ok_or_else(||io::Error::other("There is no numbered list before this one."))?;let num=match &before.num{Some(d)=>d.clone(),None=>{// The list above gets a name, so that this one can count on.
                let d=std::sync::Arc::new(lists::choice(0));let mut j=i-1;loop{let q=c.s.para_at(j);let f=c.s.format(q.end).clone();if f.list==ListKind::None||f.num.is_some(){break;}let d=d.clone();c.step(false,|c|c.s.reformat(q.start..q.start,move|p|{let l=p.indent();p.num=Some(d.clone());(p.spacing.left,p.spacing.first)=l;}));if q.start==0{break;}j=q.start-1;}d}};take(s,num);}
        7=>{let l=q.list_level().filter(|l|l.format!=0).ok_or_else(||io::Error::other("Place the cursor in a numbered list first."))?;if let Some(v)=forms::ask(hwnd,"Start the list at","",&[forms::Field::Line("Number",l.start.to_string())]){let v:i32=v[0].trim().parse().ok().filter(|v|(0..=100_000).contains(v)).ok_or_else(||io::Error::other("Enter a whole number."))?;restart(&mut *p,v)?;}}
        _=>{if let Some(k)=popup(hwnd,&lists::CHOICES){let s=&mut *p;let d=std::sync::Arc::new(lists::choice(k));each(s,|p|{p.num=Some(d.clone());let l=&d.levels[p.level as usize];p.list=l.kind();(p.spacing.left,p.spacing.first)=(l.left,l.first);});}}
    }std::result::Result::Ok(())
}}
/// This item and those of its list behind it count from a number of their own.
unsafe fn restart(s:&mut State,from:i32)->io::Result<()>{unsafe{
    let q=now(s);if q.list_level().is_none_or(|l|l.format==0){return Err(io::Error::other("Place the cursor in a numbered list first."));}
    let mut d=q.num.as_ref().map_or_else(||lists::choice(0),|n|(**n).clone());let new=lists::choice(0);d.id=new.id;d.chain=new.chain;d.again=vec![];d.levels[q.level as usize].start=from;take(s,std::sync::Arc::new(d));std::result::Result::Ok(())
}}
/// Give the rest of the list at the cursor to another one.
unsafe fn take(s:&mut State,num:std::sync::Arc<lists::ListDef>){unsafe{
    let old=now(s).num;let Some(c)=crate::text_control::core(s.edit) else{return};let mut at=c.s.para_at(c.range().0);let mut end=at.end;loop{let f=c.s.format(at.end);if f.list==ListKind::None&&old.is_none()||at.end>=c.s.len(){break;}if f.num==old&&f.list!=ListKind::None{end=at.end;}at=c.s.para_at(at.end+1);if at.end==end{break;}}
    let f=c.s.format(at.end);if at.end>=c.s.len()&&f.num==old&&f.list!=ListKind::None{end=at.end;}let from=c.s.para_at(c.range().0).start;c.step(false,|c|c.s.reformat(from..end,|p|if p.num==old&&p.list!=ListKind::None{let l=p.indent();p.num=Some(num.clone());(p.spacing.left,p.spacing.first)=l;}));crate::text_control::report(s.edit);s.dirty=true;
}}
fn say(t:&[Tab])->String{t.iter().map(|t|format!("{:.2} {}{}",t.at as f64/567.0,["left","centre","right","decimal"][t.kind.min(3) as usize],["", " dots"," dashes"," line"][t.lead.min(3) as usize])).collect::<Vec<_>>().join("\r\n")}
/// One stop on each line: a distance, a side, and what fills the space.
pub(super) fn read_tabs(t:&str)->io::Result<Vec<Tab>>{
    let mut v:Vec<Tab>=vec![];for l in t.lines().map(str::trim).filter(|l|!l.is_empty()){let l=l.to_lowercase().replace(',',".");let split=l.find(|c:char|!(c.is_ascii_digit()||c=='.'||c=='-')).unwrap_or(l.len());let bad=||io::Error::other(format!("This tab stop cannot be read: {l}"));
        let n:f64=l[..split].parse().map_err(|_|bad())?;let rest=&l[split..];let at=(n*if rest.contains("in")&&!rest.contains("line")||rest.contains('"'){1440.0}else if rest.contains("pt"){20.0}else{567.0}).round() as i32;if !(1..=31680).contains(&at){return Err(bad());}
        v.retain(|t|t.at!=at);v.push(Tab{at,kind:if rest.contains("cent"){1}else if rest.contains("right"){2}else if rest.contains("dec"){3}else{0},lead:if rest.contains("dot"){1}else if rest.contains("dash"){2}else if rest.contains("line"){3}else{0}});}
    if v.len()>50{return Err(io::Error::other("A paragraph can have 50 tab stops."));}v.sort_by_key(|t|t.at);std::result::Result::Ok(v)
}
pub(super) unsafe fn tabs(hwnd:HWND,p:*mut State)->io::Result<()>{unsafe{
    let mut text=say(&now(&*p).tabs);loop{let Some(v)=forms::ask(hwnd,"Tab stops","One stop on each line, in cm: 8 centre, 16 right dots\nSides: left, centre, right, decimal. Filled with: dots, dashes, line",&[forms::Field::Area("Stops",text)]) else{return std::result::Result::Ok(())};
        match read_tabs(&v[0]){std::result::Result::Ok(t)=>{each(&mut *p,|p|p.tabs=t.clone());return std::result::Result::Ok(());}Err(e)=>{if cfg!(test){return Err(e);}MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Tab stops").as_ptr(),MB_OK|MB_ICONINFORMATION);text=v[0].clone();}}}
}}
const EDGES:[(&str,u8);8]=[("Box",15),("Line above",1),("Line below",4),("Lines above and below",5),("Line on the left",2),("Line on the right",8),("Thicker lines",0),("No lines",0)];
pub(super) unsafe fn lines(hwnd:HWND,p:*mut State)->io::Result<()>{unsafe{
    let mut names:Vec<&str>=EDGES.iter().map(|e|e.0).collect();names.push("Line colour...");let Some(n)=popup(hwnd,&names) else{return std::result::Result::Ok(())};
    if n==8{let c=match dropdown::tint(hwnd,Cmd::Para(Pa::Lines),"Black",None,&[]){Some(dropdown::Tint::Color(c))=>c,Some(_)=>0,None=>return std::result::Result::Ok(())};each(&mut *p,|p|{if p.band.edges==0{p.band.edges=15;p.band.width=4;}p.band.color=c;});return std::result::Result::Ok(());}
    each(&mut *p,|p|{let b=&mut p.band;match n{6=>{if b.edges==0{b.edges=15;}b.width=match b.width{0..=4=>8,5..=8=>12,9..=12=>18,13..=18=>24,_=>4};}7=>*b=Band{fill:b.fill,..Band::default()},_=>{b.edges=EDGES[n].1;b.width=b.width.max(4);}}});std::result::Result::Ok(())
}}
pub(super) unsafe fn fill(hwnd:HWND,p:*mut State)->io::Result<()>{unsafe{if let Some(c)=dropdown::tint(hwnd,Cmd::Para(Pa::Fill),"No shading",now(&*p).band.fill,&[]){let c=if let dropdown::Tint::Color(c)=c{Some(c)}else{None};each(&mut *p,|p|p.band.fill=c);}std::result::Result::Ok(())}}
pub(super) unsafe fn run(hwnd:HWND,p:*mut State,c:Pa){unsafe{let r=match c{Pa::Tabs=>tabs(hwnd,p),Pa::Lines=>lines(hwnd,p),Pa::Fill=>fill(hwnd,p)};if IsWindow(hwnd)!=0&&let Err(e)=r{(*p).status=e.to_string();}}}
#[cfg(test)]mod tests{use super::*;
unsafe fn open()->(HWND,*mut State){unsafe{SetKeyboardState([0u8;256].as_ptr());let h=create(null_mut(),false,None,false);(h,GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State)}}
fn labels(s:&State)->Vec<String>{let c=unsafe{crate::text_control::core(s.edit)}.unwrap();let m=crate::text_pages::labels(&c.s);let mut k:Vec<_>=m.into_iter().collect();k.sort_by_key(|v|v.0);k.into_iter().map(|v|v.1.to_string()).collect()}
fn words(t:&str){forms::WORDS.with(|w|*w.borrow_mut()=Some([vec![Some(t.to_owned())]].into()));}
unsafe fn done(h:HWND,p:*mut State){unsafe{dropdown::CHOICES.with(|c|*c.borrow_mut()=None);forms::WORDS.with(|w|*w.borrow_mut()=None);(*p).dirty=false;DestroyWindow(h);}}
#[test]fn lists_have_levels_and_restart(){unsafe{
    let (h,p)=open();let s=&mut *p;load_document(s.edit,&Document::from_text("A\nB\nC\nD\nE")).unwrap();select_range(s.edit,0,9);let pick=|v:&[usize]|dropdown::CHOICES.with(|c|*c.borrow_mut()=Some(v.iter().copied().collect()));
    pick(&[1]);command(h,p,Cmd::List);assert_eq!(labels(s),["1.","2.","3.","4.","5."]);
    select_range(s.edit,2,4);pick(&[3]);command(h,p,Cmd::List);assert_eq!(labels(s),["1.","a.","2.","3.","4."]);
    // Tab and Shift+Tab at the beginning of an item do the same.
    select_range(s.edit,4,4);send(s.edit,WM_CHAR,9,0);assert_eq!(labels(s),["1.","a.","b.","2.","3."]);assert_eq!(raw_units(s.edit).unwrap().iter().filter(|u|**u==9).count(),0);
    select_range(s.edit,6,6);pick(&[5]);command(h,p,Cmd::List);assert_eq!(labels(s),["1.","a.","b.","1.","2."]);
    pick(&[8,1]);select_range(s.edit,0,9);command(h,p,Cmd::List);assert_eq!(labels(s),["1","1.1","1.2","2","3"]);
    let d=extract(s.edit).unwrap();let b=docx::encode_docx(&d).unwrap();let file=std::env::temp_dir().join(format!("office-lists-{}.docx",std::process::id()));fs::write(&file,&b).unwrap();open_input(&mut *p,&file).unwrap();fs::remove_file(&file).unwrap();assert_eq!(labels(&*p),["1","1.1","1.2","2","3"]);
    // Enter on an empty item goes up before it ends the list.
    let s=&mut *p;select_range(s.edit,5,5);send(s.edit,WM_CHAR,13,0);assert_eq!(labels(s).len(),6);send(s.edit,WM_CHAR,13,0);assert_eq!(labels(s),["1","1.1","1.2","2","3","4"]);send(s.edit,WM_CHAR,13,0);assert_eq!(labels(s).len(),5);done(h,p);
}}
#[test]fn tabs_reach_their_stops(){unsafe{
    assert_eq!(read_tabs("8 centre\n16 right dots\n1 in").unwrap(),[Tab{at:1440,kind:0,lead:0},Tab{at:4536,kind:1,lead:0},Tab{at:9072,kind:2,lead:1}]);assert!(read_tabs("somewhere").is_err());
    let (h,p)=open();let s=&mut *p;load_document(s.edit,&Document::from_text("Left\tMiddle\tRight\nSum\t12.50\nLonger sum\t1234.5")).unwrap();select_range(s.edit,0,0);
    words("7.5 centre\n15 right dots");command(h,p,Cmd::Para(Pa::Tabs));select_range(s.edit,19,30);words("10 decimal");command(h,p,Cmd::Para(Pa::Tabs));
    let c=crate::text_control::core(s.edit).unwrap();c.layout();let q=&c.pages.pages[0].lines;let l=&q[0];let x=|l:&crate::text_pages::Line,a:usize|l.x+l.text.x_of(&l.row,a);let left=1440.0;
    let mid=(x(l,5)+x(l,11))/2.0-left;assert!((mid-7.5*567.0).abs()<3.0,"{mid}");let right=x(l,17)-left;assert!((right-15.0*567.0).abs()<3.0,"{right}");assert_eq!(l.row.bits.iter().filter(|b|b.lead==1).count(),1);
    // The points of both numbers stand below each other.
    let (a,b)=(x(&q[1],6),x(&q[2],15));assert!((a-b).abs()<2.0&&(a-left-5670.0).abs()<3.0,"{a} {b}");
    each(s,|p|p.band=Band{fill:Some(0xffee99),edges:15,color:0x336699,width:8});let d=extract(s.edit).unwrap();let back=docx::read_docx_reader(io::Cursor::new(docx::encode_docx(&d).unwrap())).unwrap();for (a,b) in d.paragraphs.iter().zip(&back.paragraphs){assert_eq!((&a.tabs,a.band),(&b.tabs,b.band));}
    let dc=GetDC(null_mut());let v=complete_pages(s.edit,dc,s.setup).unwrap();let i=rendered_page(s.edit,dc,s.setup,&v[..1],&s.parts,1,1).unwrap();ReleaseDC(null_mut(),dc);assert!(i.bgra.chunks_exact(4).filter(|p|p[2]>240&&p[1]>220&&p[0]<170).count()>2000,"the ground is painted");done(h,p);
}}
#[test]fn the_ruler_sets_stops_and_indents(){unsafe{
    let (h,p)=open();let s=&mut *p;load_document(s.edit,&Document::from_text("Some words")).unwrap();let (w,hh,dpi)=logical_size(h);let (gx,_,gw,_)=pages::active_sheet(s,w,hh);let y=content_top(s)-8;let xy=|t:i32,y:i32|{let x=gx+gw*(1440+t)/11906;(((x*dpi/96) as u16 as isize)|(((y*dpi/96) as u16 as isize)<<16),x)};
    let go=|a:(i32,i32),b:(i32,i32)|{send(h,WM_LBUTTONDOWN,0,xy(a.0,a.1).0);send(h,WM_MOUSEMOVE,0,xy(b.0,b.1).0);send(h,WM_LBUTTONUP,0,xy(b.0,b.1).0);};
    go((4000,y),(4000,y));let t=now(&*p).tabs;assert_eq!(t.len(),1);assert!((t[0].at-4000).abs()<100,"{t:?}");go((t[0].at,y),(6000,y));let t=now(&*p).tabs;assert!(t.len()==1&&(t[0].at-6000).abs()<100,"{t:?}");go((t[0].at,y),(6000,y+90));assert!(now(&*p).tabs.is_empty(),"pulled off the ruler");
    let s=&mut *p;select_range(s.edit,0,0);go((60,y),(720,y));let q=now(&*p).spacing;assert!((q.left-720).abs()<=90,"{q:?}");go((q.left+q.first+60,y-10),(q.left+1000,y-10));let r=now(&*p).spacing;assert!(r.left==q.left&&r.first>500,"{r:?}");done(h,p);
}}
#[test]fn contents_are_made_again(){unsafe{
    let (h,p)=open();let s=&mut *p;let mut d=Document::from_text("One\ntext\nTwo\ntext");d.paragraphs[0].heading=1;d.paragraphs[2].heading=2;d.paragraphs[2].page_break_before=true;load_document(s.edit,&d).unwrap();s.pages.clear();ensure_pages(s);assert_eq!(insert_contents(s.edit,s.setup).unwrap(),2);
    let t=extract(s.edit).unwrap();assert_eq!(t.plain(),"Contents\nOne\t1\nTwo\t2\nOne\ntext\nTwo\ntext");assert_eq!(t.paragraphs[1].tabs[0].lead,1);let at=t.plain().rfind("text").unwrap();
    select_range(s.edit,at as i32,at as i32);let mut e=extract(s.edit).unwrap();e.paragraphs[5].heading=0;e.paragraphs[6].heading=1;load_document(s.edit,&e).unwrap();assert_eq!(insert_contents(s.edit,s.setup).unwrap(),2);assert_eq!(extract(s.edit).unwrap().plain(),"Contents\nOne\t1\ntext\t2\nOne\ntext\nTwo\ntext");done(h,p);
}}
}

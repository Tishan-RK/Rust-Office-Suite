//! Fields in the text: formulas that follow their table, and places to fill in.
use super::*;
use crate::docx::{Field,FieldKind,Table};
use std::sync::Arc;
const EMPTY:&str="Click to enter text";const CHOOSE:&str="Choose an item";const DAY:&str="Choose a date";
type Core=crate::text_control::Core;
/// The stretch of the field around a unit.
fn around(c:&Core,at:usize)->Option<(std::ops::Range<usize>,Arc<Field>)>{let f=c.s.look(at).field.clone().filter(|_|at<c.s.len())?;let same=|i:usize|c.s.look(i).field.as_ref().is_some_and(|g|g.id==f.id)&&c.s.units[i]!=13&&c.s.units[i]!=7;if !same(at){return None;}let mut a=at;while a>0&&same(a-1){a-=1;}let mut b=at+1;while b<c.s.len()&&same(b){b+=1;}Some((a..b,f))}
pub(super) fn next_id()->i32{static N:std::sync::atomic::AtomicI32=std::sync::atomic::AtomicI32::new(0);let t=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0,|d|d.as_millis() as i64);((t%2_000_000_000) as i32).wrapping_add(N.fetch_add(7,std::sync::atomic::Ordering::Relaxed)).clamp(1,i32::MAX)}
/// Put other words in a field; it is no longer waiting to be filled in.
unsafe fn fill(s:&mut State,r:std::ops::Range<usize>,f:&Field,text:&str){unsafe{
    let Some(c)=crate::text_control::core(s.edit) else{return};let mut style=(**c.s.look(r.start)).clone();if f.hint{style.color=0;}style.field=Some(Arc::new(Field{hint:false,..f.clone()}));
    c.exchange(r.clone(),text,style);crate::text_control::report(s.edit);s.dirty=true;
}}
/// A click in a field that is not simply text. True when it was handled.
pub(super) unsafe fn click(hwnd:HWND,p:*mut State,x:i32,y:i32)->bool{unsafe{
    let s=&mut *p;if GetKeyState(VK_SHIFT as i32)<0{return false;}let Some((r,f))=crate::text_control::core(s.edit).and_then(|c|{let at=c.over(x,y)?;around(c,at)}) else{return false};if matches!(f.kind,FieldKind::Formula|FieldKind::Number)||f.kind==FieldKind::Text&&!f.hint{return false;}
    SetFocus(s.edit);let units=|s:&State|crate::text_control::core(s.edit).map(|c|String::from_utf16_lossy(&c.s.units[r.clone()])).unwrap_or_default();
    match f.kind{
        FieldKind::Check=>{let on=units(s).contains('\u{2612}');fill(s,r.clone(),&f,if on{"\u{2610}"}else{"\u{2612}"});select_range(s.edit,r.start as i32+1,r.start as i32+1);},
        FieldKind::Text=>select_range(s.edit,r.start as i32,r.end as i32),
        FieldKind::Drop=>{select_range(s.edit,r.start as i32,r.end as i32);pages::sync(hwnd,s,false);let list:Vec<&str>=f.items.iter().map(|v|v.as_str()).collect();if list.is_empty(){return true;}if let Some(n)=popup(hwnd,&list){let s=&mut *p;fill(s,r,&f,&f.items[n]);}},
        _=>{select_range(s.edit,r.start as i32,r.end as i32);pages::sync(hwnd,s,false);let today=words::today();let list:Vec<&str>=today.iter().map(|v|v.as_str()).chain(Some("Another date...")).collect();if let Some(n)=popup(hwnd,&list){let text=if n<today.len(){today[n].clone()}else{match forms::ask(hwnd,"Date","",&[forms::Field::Line("Date",if f.hint{String::new()}else{units(&*p)})]){Some(v) if !v[0].trim().is_empty()=>v[0].trim().to_owned(),_=>return true}};fill(&mut *p,r,&f,&text);}}
    }
    pages::sync(hwnd,&mut *p,false);InvalidateRect(hwnd,null(),0);true
}}
/// A new place to fill in at the cursor.
pub(super) unsafe fn insert(hwnd:HWND,p:*mut State){unsafe{
    let Some(n)=popup(hwnd,&["Text to fill in","Tick box","List of choices","Date"]) else{return};
    let ask=|note:&str,fields:&[forms::Field]|forms::ask(hwnd,["Text field","Tick box","List of choices","Date field"][n],note,fields);
    let Some(v)=(if n==2{ask("One choice per line.",&[forms::Field::Line("Name",String::new()),forms::Field::Area("Choices","First\nSecond\nThird".into())])}else{ask("",&[forms::Field::Line("Name",String::new())])}) else{return};
    let mut items:Vec<String>=v.get(1).map(|t|t.lines().map(|l|l.trim().to_owned()).filter(|l|!l.is_empty()).collect()).unwrap_or_default();let mut seen=std::collections::HashSet::new();items.retain(|i|seen.insert(i.clone()));if n==2&&items.is_empty(){(*p).status="Enter at least one choice.".into();return;}
    add(&mut *p,[FieldKind::Text,FieldKind::Check,FieldKind::Drop,FieldKind::Date][n],v[0].trim(),items);
}}
pub(super) unsafe fn add(s:&mut State,kind:FieldKind,title:&str,items:Vec<String>){unsafe{
    let Some(c)=crate::text_control::core(s.edit) else{return};let (text,hint)=match kind{FieldKind::Check=>("\u{2610}",false),FieldKind::Drop=>(CHOOSE,true),FieldKind::Date=>(DAY,true),_=>(EMPTY,true)};
    let plain=c.typing();let mut style=plain.clone();style.field=Some(Arc::new(Field{kind,title:title.into(),code:String::new(),items,id:next_id(),hint}));if hint{style.color=0x7a7a7a;}
    let (a,b)=c.range();c.exchange(a..b,text,style);let at=a+text.encode_utf16().count();let r=c.s.units.get(at).is_none_or(|u|matches!(*u,13|7));select_range(s.edit,at as i32,at as i32);
    // A space behind it, so that writing can go on outside the field.
    if r{crate::text_control::core(s.edit).unwrap().exchange(at..at," ",plain);select_range(s.edit,at as i32+1,at as i32+1);}
    crate::text_control::report(s.edit);s.dirty=true;s.status=if kind==FieldKind::Check{"Click the box to tick it."}else{"Click the field to fill it in."}.into();
}}
// ---- formulas
/// The formula and the picture of its number in a field code.
fn parts(code:&str)->(String,Option<String>){let code=code.trim().trim_start_matches('=');let mut formula=code;let mut picture=None;if let Some(i)=code.find('\\'){formula=&code[..i];if let Some(j)=code.find("\\#"){let t=code[j+2..].trim_start();picture=Some(match t.strip_prefix('"'){Some(t)=>t.split('"').next().unwrap_or(""),None=>t.split_whitespace().next().unwrap_or("")}.to_owned());}}(formula.trim().to_owned(),picture)}
/// A number as its picture asks, such as `#,##0.00`.
fn pictured(x:f64,picture:Option<&str>)->Option<String>{
    if !x.is_finite(){return None;}let Some(p)=picture.filter(|p|p.contains(['0','#'])) else{let t=format!("{x:.6}");let t=t.trim_end_matches('0').trim_end_matches('.');return Some(if t=="-0"{"0".into()}else{t.into()});};
    let mut it=p.split(';');let first=it.next().unwrap_or("");let (p,x)=match it.next(){Some(n) if x<0.0&&n.contains(['0','#'])=>(n,-x),_=>(first,x)};let part=|c:char|matches!(c,'0'|'#'|','|'.'|'?');let a=p.find(part)?;let b=p.rfind(part)?+1;let core=&p[a..b];let x=if p[b..].contains('%'){x*100.0}else{x};
    let decimals=core.split_once('.').map_or(0,|v|v.1.len()).min(10);let t=format!("{:.decimals$}",x.abs());let (whole,rest)=t.split_once('.').map_or((t.clone(),String::new()),|v|(v.0.into(),format!(".{}",v.1)));
    let whole=if core.contains(','){let n=whole.len();whole.chars().enumerate().flat_map(|(i,c)|(i>0&&(n-i)%3==0).then_some(',').into_iter().chain(Some(c))).collect()}else{whole};let zero=t.chars().all(|c|matches!(c,'0'|'.'));Some(format!("{}{}{whole}{rest}{}",if x<0.0&&!zero{"-"}else{""},&p[..a],&p[b..]).replace('\'',""))
}
pub(super) fn code_of(formula:&str,decimals:Option<usize>)->String{let f=formula.trim().trim_start_matches('=');match decimals{None=>format!("={f}"),Some(n)=>format!("={f} \\# \"0{}{}\"",if n>0{"."}else{""},"0".repeat(n))}}
pub(super) fn result(t:&Table,at:(usize,usize),code:&str)->io::Result<String>{let (f,p)=parts(code);let x=grid_ui::formula(t,at,&f)?;pictured(x,p.as_deref()).ok_or_else(||io::Error::other("The formula has no result."))}
/// Which cell holds the cursor, counted through the document.
fn cell(c:&Core)->usize{c.s.units[..c.active.min(c.s.len())].iter().filter(|u|**u==7).count()}
fn any(c:&Core)->bool{(0..c.s.len()).any(|i|c.s.look(i).field.as_ref().is_some_and(|f|f.kind==FieldKind::Formula))}
/// The text was changed: formulas wait until the cursor leaves the cell.
pub(super) unsafe fn changed(s:&mut State){unsafe{if let Some(c)=crate::text_control::core(s.edit){s.sums=(c.s.units.contains(&7)&&c.s.has_fields()&&any(c)).then(||cell(c));}}}
pub(super) unsafe fn moved(s:&mut State){unsafe{if let Some(n)=s.sums&&crate::text_control::core(s.edit).is_some_and(|c|cell(c)!=n){recalc(s);}}}
/// Work out every formula again; the change belongs to the step before it.
pub(super) unsafe fn recalc(s:&mut State)->usize{unsafe{
    s.sums=None;let mut count=0;
    for _ in 0..6{
        let Some(c)=crate::text_control::core(s.edit) else{return count};if c.s.can().1||!any(c){return count;}let d=c.s.document();let raw=c.s.units.clone();let mut list=vec![];let mut i=0;
        while i<c.s.len(){if c.s.look(i).field.as_ref().is_some_and(|f|f.kind==FieldKind::Formula)&&let Some((r,f))=around(c,i){i=r.end.max(i+1);list.push((r,f));}else{i+=1;}}
        let mut any=false;for (r,f) in list.into_iter().rev(){
            let Some(q)=grid_ui::locate(&raw,Range{min:r.start as i32,max:r.start as i32}) else{continue};let Some(t)=d.tables.get(q.number()) else{continue};let std::result::Result::Ok(text)=result(t,(q.area.0,q.area.1),&f.code) else{continue};
            if String::from_utf16_lossy(&raw[r.clone()])==text{continue;}let c=crate::text_control::core(s.edit).unwrap();let style=(**c.s.look(r.start)).clone();let sel=(c.anchor,c.active);let n=text.encode_utf16().count();let (from,old)=(r.start,r.len());c.exchange_quietly(r,&text,style);
            let fix=|v:usize|if v>=from+old{v+n-old}else if v>from{v.min(from+n)}else{v};c.anchor=fix(sel.0);c.active=fix(sel.1);any=true;count+=1;}
        if !any{break;}
    }
    if count>0{s.view.changing+=1;crate::text_control::report(s.edit);s.view.changing-=1;s.sums=None;s.dirty=true;}count
}}
#[cfg(test)]mod tests{use super::*;use crate::docx::*;
#[test]fn numbers_follow_their_picture(){for (x,p,t) in [(1234.5,None,"1234.5"),(1234.5,Some("#,##0.00"),"1,234.50"),(-2.0,Some("0"),"-2"),(0.25,Some("0%"),"25%"),(1234567.0,Some("$#,##0"),"$1,234,567"),(-5.0,Some("0.0;(0.0)"),"(5.0)"),(-0.001,Some("0.0"),"0.0")]{assert_eq!(pictured(x,p).unwrap(),t,"{p:?}");}assert_eq!(parts(r##" =SUM(ABOVE) \# "#,##0.0" \* MERGEFORMAT "##),("SUM(ABOVE)".into(),Some("#,##0.0".into())));}
fn words(s:&State)->Vec<Vec<String>>{unsafe{extract(s.edit).unwrap().tables[0].rows.iter().map(|r|r.cells.iter().map(|c|c.paragraphs[0].runs.iter().map(|r|r.text.as_str()).collect()).collect()).collect()}}
#[test]fn formulas_follow_the_table(){unsafe{
    let h=create(null_mut(),false,None,false);let p=tabs::state(h);let s=&mut *p;blank(s);let mut d=Document::from_text("");let mut t=Table::blank(0,4,2,6000);for (r,v) in [["Item","1"],["Pen","2"],["Sum",""],["Twice",""]].iter().enumerate(){for c in 0..2{t.rows[r].cells[c].paragraphs=Document::from_text(v[c]).paragraphs;}}
    let field=|code:&str,id|Run{text:"0".into(),style:Style{field:Some(Arc::new(Field{kind:FieldKind::Formula,title:String::new(),code:code.into(),items:vec![],id,hint:false})),..Style::default()}};t.rows[2].cells[1].paragraphs[0].runs=vec![field("=SUM(ABOVE)",1)];t.rows[3].cells[1].paragraphs[0].runs=vec![field(&code_of("=B3*2",Some(2)),2)];t.rows[0].head=true;d.tables.push(t);
    load_document(s.edit,&d).unwrap();assert!(extract(s.edit).unwrap().tables[0].rows[0].head);
    let at=|t:&str|{let raw=raw_units((*p).edit).unwrap();raw.iter().position(|u|*u==t.encode_utf16().next().unwrap()).unwrap() as i32};
    let k=at("2");select_range(s.edit,k,k+1);send(s.edit,0xc2,1,wide("41").as_ptr() as isize);assert_eq!(words(s)[2][1],"0","still in the cell");select_range(s.edit,0,0);let k=at("P");select_range(s.edit,k,k);pages::sync(h,s,true);assert_eq!((words(s)[2][1].as_str(),words(s)[3][1].as_str()),("42","84.00"));
    // One undo takes back the number and what followed from it.
    send(s.edit,EM_UNDO,0,0);assert_eq!((words(s)[1][1].as_str(),words(s)[2][1].as_str()),("2","0"));pages::sync(h,s,true);assert_eq!(words(s)[2][1],"0");send(s.edit,EM_REDO,0,0);assert_eq!(words(s)[3][1],"84.00");
    // They are fields in the file, for a new file and for one that was opened.
    let mut d=extract(s.edit).unwrap();d.setup=s.setup;let b=docx::encode_docx(&d).unwrap();let codes=|b:&[u8]|docx::preserve::open(b).unwrap().document.tables[0].rows.iter().flat_map(|r|r.cells.iter().flat_map(|c|c.paragraphs[0].runs.iter().filter_map(|r|r.style.field.as_ref().map(|f|(f.code.clone(),r.text.clone()))))).collect::<Vec<_>>();
    assert_eq!(codes(&b),[("=SUM(ABOVE)".to_owned(),"42".to_owned()),("=B3*2 \\# \"0.00\"".into(),"84.00".into())]);if let Some(o)=std::env::var_os("OFFICE_DUMP"){fs::write(Path::new(&o).join("formulas.docx"),&b).unwrap();}
    s.dirty=false;DestroyWindow(h);
}}
#[test]fn places_to_fill_in(){unsafe{
    let h=create(null_mut(),false,None,false);let p=tabs::state(h);let s=&mut *p;blank(s);send(s.edit,0xc2,1,wide("Name: ").as_ptr() as isize);
    add(s,FieldKind::Text,"Name",vec![]);send(s.edit,0xc2,1,wide("\rYes ").as_ptr() as isize);add(s,FieldKind::Check,"Agree",vec![]);send(s.edit,0xc2,1,wide("\rPick ").as_ptr() as isize);add(s,FieldKind::Drop,"Colour",vec!["Red".into(),"Blue".into()]);send(s.edit,0xc2,1,wide("\rOn ").as_ptr() as isize);add(s,FieldKind::Date,"Day",vec![]);
    let mut d=extract(s.edit).unwrap();assert_eq!(d.plain(),"Name: Click to enter text \nYes \u{2610} \nPick Choose an item \nOn Choose a date ");d.setup=s.setup;let b=docx::encode_docx(&d).unwrap();
    let dir=std::env::temp_dir().join(format!("office-fields-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();let file=dir.join("form.docx");fs::write(&file,&b).unwrap();open_input(s,&file).unwrap();assert!(s.origin.is_some());
    // Fill them in and save over the original.
    let get=|s:&State,k:FieldKind|{let c=crate::text_control::core(s.edit).unwrap();(0..c.s.len()).find_map(|i|around(c,i).filter(|v|v.1.kind==k)).unwrap()};
    let (r,f)=get(s,FieldKind::Text);assert!(f.hint&&f.title=="Name");select_range(s.edit,r.start as i32,r.end as i32);send(s.edit,0xc2,1,wide("Ana").as_ptr() as isize);assert!(!get(s,FieldKind::Text).1.hint);
    let (r,f)=get(s,FieldKind::Check);fill(s,r,&f,"\u{2612}");let (r,f)=get(s,FieldKind::Drop);assert_eq!(f.items,["Red","Blue"]);fill(s,r,&f,"Blue");
    let (out,_)=docx_output(s).unwrap();if let Some(o)=std::env::var_os("OFFICE_DUMP"){fs::write(Path::new(&o).join("form.docx"),&b).unwrap();fs::write(Path::new(&o).join("form-filled.docx"),&out).unwrap();}
    let back=docx::preserve::open(&out).unwrap().document;assert_eq!(back.plain(),"Name: Ana \nYes \u{2612} \nPick Blue \nOn Choose a date ");let f:Vec<_>=back.paragraphs.iter().flat_map(|p|&p.runs).filter_map(|r|r.style.field.as_ref().map(|f|(f.kind,f.hint))).collect();assert_eq!(f,[(FieldKind::Text,false),(FieldKind::Check,false),(FieldKind::Drop,false),(FieldKind::Date,true)]);
    use std::io::Read;let mut z=zip::ZipArchive::new(std::io::Cursor::new(&out)).unwrap();let mut x=String::new();z.by_name("word/document.xml").unwrap().read_to_string(&mut x).unwrap();assert!(x.contains(r#"<w14:checked w14:val="1"/>"#),"{x}");assert_eq!(x.matches("showingPlcHdr").count(),1);
    s.dirty=false;DestroyWindow(h);fs::remove_dir_all(dir).unwrap();
}}
}

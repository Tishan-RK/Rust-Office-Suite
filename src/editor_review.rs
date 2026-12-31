//! Track changes, format painter and small insert commands.
use super::*;
use docx::preserve;
pub(super) const AUTHOR:&str="Rust Office";
/// Current time as an XML timestamp (UTC).
pub(super) fn now()->String{
    let s=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64;stamp(s)
}
fn stamp(s:i64)->String{
    let (days,t)=(s.div_euclid(86400),s.rem_euclid(86400));let z=days+719468;let era=z.div_euclid(146097);let doe=z.rem_euclid(146097);let yoe=(doe-doe/1460+doe/36524-doe/146096)/365;let doy=doe-(365*yoe+yoe/4-yoe/100);let mp=(5*doy+2)/153;
    let (d,m)=(doy-(153*mp+2)/5+1,if mp<10{mp+3}else{mp-9});format!("{:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",yoe+era*400+(m<=2) as i64,t/3600,t/60%60,t%60)
}
/// Show a package in the editor and make it the source of later saves.
pub(super) unsafe fn reload(s:&mut State,bytes:Vec<u8>)->io::Result<()>{unsafe{
    let opened=preserve::open(&bytes)?;let d=opened.document;s.loading=true;let result=load_document(s.edit,&d);s.loading=false;result?;
    s.parts=d.parts;s.setup=parts_geometry(d.setup,&s.parts);s.pages.clear();s.page=0;s.outline_dirty=true;adopt(s,bytes)?;
    send(s.edit,EM_EMPTYUNDOBUFFER,0,0);select_range(s.edit,0,0);count(s);std::result::Result::Ok(())
}}
/// Start or stop recording. Either way the current content becomes the new starting point.
pub(super) unsafe fn set_tracking(s:&mut State,on:bool)->io::Result<()>{unsafe{
    if s.track==on{return std::result::Result::Ok(());}
    let (bytes,_)=docx_output(s)?;if !s.save_note.is_empty(){return Err(io::Error::other(s.save_note.clone()));}
    let old=s.origin.take();if let Err(e)=adopt(s,bytes){s.origin=old;return Err(e);}
    s.track=on;s.status=if on{"Track changes is on. Edits are recorded as insertions and deletions when you save as DOCX."}else{"Track changes is off. Changes recorded so far are kept."}.into();std::result::Result::Ok(())
}}
/// Accept or reject everything recorded, including changes made by others.
pub(super) unsafe fn resolve_all(s:&mut State,accept:bool)->io::Result<bool>{unsafe{
    let (bytes,_)=docx_output(s)?;let (ins,del)=preserve::revisions(&bytes);let done=preserve::resolve(&bytes,accept)?;
    if done==bytes||(ins,del)==(0,0)&&preserve::resolve(&bytes,true)?==bytes{return std::result::Result::Ok(false);}
    let track=s.track;if let Err(e)=reload(s,done){reload(s,bytes)?;return Err(e);}
    s.track=track;s.dirty=true;s.status=format!("{} {ins} insertion(s) and {del} deletion(s).",if accept{"Accepted"}else{"Rejected"});std::result::Result::Ok(true)
}}
/// Copied appearance waiting to be applied to the next selection.
pub(super) struct Painter{chars:CharFormat,para:ParaFormat}
pub(super) unsafe fn pick_up(edit:HWND)->Painter{unsafe{let mut para=pf();send(edit,EM_GETPARAFORMAT,0,&mut para as *mut _ as isize);Painter{chars:char_fmt(edit),para}}}
pub(super) unsafe fn paint(s:&mut State)->bool{unsafe{
    let sel=selection(s.edit);if sel.min>=sel.max{return false;}let Some(p)=s.painter.take() else{return false};
    let mut c=p.chars;c.mask&=FORMAT_MASK|CFM_BOLD|CFM_ITALIC|CFM_UNDERLINE|CFM_STRIKE|CFM_SIZE|CFM_FACE|CFM_COLOR|CFM_BACKCOLOR|CFM_SCRIPT;if c.mask&CFM_FACE!=0{authored_font(s.edit,&from_cf(&c).font);}send(s.edit,EM_SETCHARFORMAT,1,&c as *const _ as isize);
    // Whole paragraphs also take alignment, spacing and indents.
    if raw_units(s.edit).is_ok_and(|v|v.get(sel.min as usize..sel.max as usize).is_some_and(|v|v.contains(&13))){let mut f=p.para;f.mask=0x100|0xc0|8|7;send(s.edit,EM_SETPARAFORMAT,0,&f as *const _ as isize);}
    s.dirty=true;s.status="Formatting applied.".into();true
}}
/// Start a new page at the cursor, or remove the break the cursor stands behind.
pub(super) unsafe fn page_break(edit:HWND)->io::Result<bool>{unsafe{
    if active_row(edit).is_ok(){return Err(io::Error::other("Place the cursor outside the table."));}
    let sel=selection(edit);let raw=raw_units(edit)?;let start=sel.min==0||raw.get(sel.min as usize-1)==Some(&13);
    let set=|on:bool|{let mut f=pf();f.mask=0x80000;f.reserved=if on{8}else{0};send(edit,EM_SETPARAFORMAT,0,&f as *const _ as isize);};
    // A break that came with the file sits just before the cursor.
    if sel.min==sel.max&&let Some(at)=[1,2].into_iter().map(|k|sel.min-k).find(|i|*i>=0&&raw[*i as usize]==12&&(*i==sel.min-1||raw[*i as usize+1]==13)){select_range(edit,at,at+1);send(edit,0xc2,1,wide("").as_ptr() as isize);return std::result::Result::Ok(false);}
    if start&&sel.min>0&&sel.min==sel.max{let mut f=pf();send(edit,EM_GETPARAFORMAT,0,&mut f as *mut _ as isize);let on=f.reserved&8==0;set(on);return std::result::Result::Ok(on);}
    send(edit,0xc2,1,wide("\r").as_ptr() as isize);let at=sel.min+1;select_range(edit,at,at);set(true);std::result::Result::Ok(true)
}}
/// End a section before the cursor; the one that follows begins as asked.
pub(super) unsafe fn section_break(s:&mut State,start:u8)->io::Result<()>{unsafe{
    if active_row(s.edit).is_ok(){return Err(io::Error::other("Place the cursor outside the table."));}
    let now=here(s);let c=crate::text_control::core(s.edit).ok_or_else(||io::Error::other("The section could not be made."))?;
    // At the beginning of a paragraph the one before it can end the section.
    let at=selection(s.edit).min.max(0) as usize;let u=&c.s.units;let end=(at>1&&u[at-1]==13&&u[at-2]!=65531&&c.s.format(at-1).section.is_none()).then_some(at-1);
    let mark=c.end_part(at,end,now);crate::text_control::report(s.edit);select_range(s.edit,mark as i32+1,mark as i32+1);let q=PageSetup{start,..now};set_here(s,q);std::result::Result::Ok(())
}}
/// Take away the break before this section, or after it in the first one.
pub(super) unsafe fn join_section(s:&mut State)->io::Result<()>{unsafe{
    let c=crate::text_control::core(s.edit).ok_or_else(||io::Error::other("No text"))?;let n=c.part_at(c.active);if c.sections.len()<2{return Err(io::Error::other("The document has one section."));}
    c.join_part(n.saturating_sub(1));crate::text_control::report(s.edit);std::result::Result::Ok(())
}}
pub(super) unsafe fn blank_page(edit:HWND)->io::Result<()>{unsafe{
    if active_row(edit).is_ok(){return Err(io::Error::other("Place the cursor outside the table."));}
    let at=selection(edit).max;select_range(edit,at,at);send(edit,0xc2,1,wide("\r\r").as_ptr() as isize);
    for k in [at+1,at+2]{select_range(edit,k,k);let mut f=pf();f.mask=0x80000;f.reserved=8;send(edit,EM_SETPARAFORMAT,0,&f as *const _ as isize);}
    select_range(edit,at+1,at+1);std::result::Result::Ok(())
}}
pub(super) const CAPTIONS:[&str;3]=["Figure","Table","Equation"];
/// Add a numbered caption below the current paragraph and select its text.
pub(super) unsafe fn caption(edit:HWND,kind:usize)->io::Result<u32>{unsafe{
    if active_row(edit).is_ok(){return Err(io::Error::other("Place the cursor outside the table."));}
    let raw=raw_units(edit)?;let name=CAPTIONS[kind];let text=String::from_utf16_lossy(&raw);
    let number=text.split('\r').filter_map(|p|p.trim_start().strip_prefix(name)?.trim_start().split(|c:char|!c.is_ascii_digit()).next()?.parse::<u32>().ok()).max().unwrap_or(0)+1;
    let from=selection(edit).max.max(0) as usize;let at=raw.iter().enumerate().skip(from).find(|(_,u)|**u==13).map_or(raw.len(),|(i,_)|i) as i32;
    let label=format!("\r{name} {number}: ");let hint="Enter caption";select_range(edit,at,at);send(edit,0xc2,1,wide(&format!("{label}{hint}")).as_ptr() as isize);
    let start=at+label.encode_utf16().count() as i32;select_range(edit,start,start+hint.len() as i32);std::result::Result::Ok(number)
}}
pub(super) const SYMBOLS:&[&str]=&["\u{a9}  Copyright","\u{ae}  Registered","\u{2122}  Trade mark","\u{20ac}  Euro","\u{a3}  Pound","\u{a5}  Yen","\u{20b9}  Rupee","\u{a7}  Section","\u{b6}  Paragraph","\u{2020}  Dagger","\u{2022}  Bullet","\u{2026}  Ellipsis","\u{2013}  En dash","\u{2014}  Em dash","\u{a0}  Non-breaking space","\u{b0}  Degree","\u{b1}  Plus or minus","\u{d7}  Multiply","\u{f7}  Divide","\u{2260}  Not equal","\u{2248}  Approximately","\u{2264}  Less or equal","\u{2265}  Greater or equal","\u{221e}  Infinity","\u{221a}  Square root","\u{2211}  Sum","\u{222b}  Integral","\u{b5}  Micro","\u{3c0}  Pi","\u{3b1}  Alpha","\u{3b2}  Beta","\u{3a9}  Omega","\u{2190}  Left arrow","\u{2192}  Right arrow","\u{2191}  Up arrow","\u{2193}  Down arrow","\u{2713}  Tick","\u{bd}  One half","\u{bc}  One quarter","\u{be}  Three quarters"];
pub(super) unsafe fn symbol(edit:HWND,n:usize){unsafe{let c=SYMBOLS[n].chars().next().unwrap().to_string();send(edit,0xc2,1,wide(&c).as_ptr() as isize);}}
/// Paragraph flow bits: 2 keeps lines together, 4 keeps with the next paragraph.
pub(super) unsafe fn flow(edit:HWND,n:usize){unsafe{
    let bits=[4,2,0][n];let mut cur=pf();send(edit,EM_GETPARAFORMAT,0,&mut cur as *mut _ as isize);
    let mut f=pf();if n==2{f.mask=0x60000;}else{f.mask=(bits as u32)<<16;f.reserved=cur.reserved&bits^bits;}send(edit,EM_SETPARAFORMAT,0,&f as *const _ as isize);
}}
#[cfg(test)]mod tests{use super::*;#[test]fn timestamps(){assert_eq!(stamp(0),"1970-01-01T00:00:00Z");assert_eq!(stamp(951_827_696),"2000-02-29T12:34:56Z");assert_eq!(stamp(1_798_416_000),"2026-12-28T00:00:00Z");}}

//! Charts from tables, text boxes, envelopes and labels, one-by-one review of
//! tracked changes, and rendered template pictures.
use super::*;
use crate::docx::preserve;
use std::cell::RefCell;
use std::collections::HashMap;

pub(super) unsafe fn text_to_table(edit:HWND,p:&PageSetup)->io::Result<()>{unsafe{
    let raw=raw_units(edit)?;let sel=selection(edit);let from=raw[..(sel.min.max(0) as usize).min(raw.len())].iter().rposition(|u|*u==13).map_or(0,|i|i+1);let mut to=(sel.max.max(0) as usize).min(raw.len());if sel.min==sel.max{return Err(io::Error::other("Select the lines that should become rows first."));}
    if raw[to-1]!=13{to=raw[to..].iter().position(|u|*u==13).map_or(raw.len(),|i|to+i+1);}let part=&raw[from..to];if part.iter().any(|u|matches!(u,7|12|65529..=65532)){return Err(io::Error::other("Select plain lines without tables, pictures or page breaks."));}
    let text=String::from_utf16_lossy(part);let lines:Vec<&str>=text.trim_end_matches('\r').split('\r').collect();let sep=['\t',';',','].into_iter().find(|s|lines.iter().all(|l|l.contains(*s))).unwrap_or('\t');
    let cells:Vec<Vec<&str>>=lines.iter().map(|l|l.split(sep).map(str::trim).collect()).collect();let cols=cells.iter().map(Vec::len).max().unwrap_or(1);if cols>12||lines.len()>200{return Err(io::Error::other("A table made from text can have up to 200 rows and 12 columns."));}
    let style=from_cf(&char_fmt(edit));let width=pages::frame_width(*p)/cols as i32;let cell=|t:&str|{let mut q=Document::from_text(t).paragraphs.remove(0);for r in &mut q.runs{r.style=Style{font:style.font.clone(),size:style.size,..Style::default()};}docx::Cell{width,look:docx::CellLook::default(),paragraphs:vec![q]}};
    let mut d=Document::default();d.tables.push(Table{at:0,rows:cells.iter().map(|r|docx::Row{head:false,cells:(0..cols).map(|i|cell(r.get(i).copied().unwrap_or(""))).collect()}).collect()});d.paragraphs.push(Paragraph::default());
    select_range(edit,from as i32,to as i32);insert_doc(edit,&d)
}}

// ---- envelopes and labels
pub(super) fn envelope_page(kind:usize,address:&str)->Document{
    let lines:Vec<&str>=address.split(['\r','\n','\u{b}']).map(str::trim).filter(|l|!l.is_empty()).take(6).collect();let mut d=Document::default();
    let para=|t:&str,size:u16,left:i32|{let mut p=Document::from_text(t).paragraphs.remove(0);for r in &mut p.runs{r.style.size=size;}p.spacing=Spacing{before:0,after:0,left,..Spacing::default()};p};
    if kind<3{
        let (w,h)=[(12472,6236),(12983,9184),(13680,5940)][kind];d.setup=PageSetup{width:w,height:h,left:560,right:560,top:480,bottom:400,..PageSetup::default()};
        for t in ["Sender name","Street","Town and postcode"]{d.paragraphs.push(para(t,18,0));}for _ in 0..if h>7000{9}else{4}{d.paragraphs.push(para("",22,0));}
        let to=if lines.is_empty(){vec!["Recipient name","Street","Town and postcode"]}else{lines};for t in to{d.paragraphs.push(para(t,26,w*9/20));}
    }else{
        let (cols,rows,w,h)=if kind==3{(2,7,11906,16838)}else{(3,10,12240,15840)};d.setup=PageSetup{width:w,height:h,left:400,right:400,top:600,bottom:400,..PageSetup::default()};
        let to=if lines.is_empty(){vec!["Name","Street","Town and postcode"]}else{lines};let per=if kind==3{7}else{5};let width=(w-800)/cols as i32;
        let cell=||docx::Cell{width,look:docx::CellLook{edges:0,..docx::CellLook::default()},paragraphs:(0..per).map(|i|if i==0{para("",20,140)}else{para(to.get(i-1).copied().unwrap_or(""),20,140)}).collect()};
        d.tables.push(Table{at:0,rows:(0..rows).map(|_|docx::Row{head:false,cells:(0..cols).map(|_|cell()).collect()}).collect()});d.paragraphs.push(para("",2,0));
    }d
}
pub(super) unsafe fn envelope(hwnd:HWND,s:&mut State){unsafe{
    let Some(kind)=popup(hwnd,&["Envelope DL (220 × 110 mm)","Envelope C5 (229 × 162 mm)","Envelope No. 10 (9½ × 4⅛ in)","Labels, 2 × 7 on A4","Labels, 3 × 10 on Letter"]) else{return};
    let sel=selection(s.edit);let address=raw_units(s.edit).ok().and_then(|r|r.get(sel.min.max(0) as usize..sel.max.max(0) as usize).map(|v|String::from_utf16_lossy(&v.iter().copied().filter(|u|!matches!(u,7|65529..=65532)).collect::<Vec<_>>()))).unwrap_or_default();let d=envelope_page(kind,&address);
    if let Err(e)=tabs::in_tab(hwnd,true,|n|{load_template(n,&d)?;n.name=if kind<3{"Envelope"}else{"Labels"}.into();n.status=if address.trim().is_empty(){"Type the addresses. Tip: select an address first and it is filled in for you."}else{"The selected address was filled in."}.into();std::result::Result::Ok(())}){s.status=e.to_string();InvalidateRect(hwnd,null(),0);}
}}

// ---- tracked changes, one at a time
pub(super) unsafe fn changes(hwnd:HWND,s:&mut State){unsafe{
    let result=(||->io::Result<Option<bool>>{
        let (bytes,_)=docx_output(s)?;let list=preserve::change_list(&bytes)?;if list.is_empty(){s.status="There are no tracked changes in this document.".into();return std::result::Result::Ok(None);}
        let names:Vec<String>=list.iter().take(200).map(|c|{let t:String=c.text.chars().take(44).collect();format!("{}{}{}",c.kind,if t.is_empty(){String::new()}else{format!(": {t}{}",if c.text.chars().count()>44{"…"}else{""})},if c.author.is_empty(){String::new()}else{format!("  ({})",c.author)})}).collect();
        let refs:Vec<&str>=names.iter().map(String::as_str).collect();let Some(i)=popup(hwnd,&refs) else{return std::result::Result::Ok(None)};let Some(n)=popup(hwnd,&["Accept this change","Reject this change"]) else{return std::result::Result::Ok(None)};
        let done=preserve::resolve_one(&bytes,i,n==0)?;let track=s.track;if let Err(e)=review::reload(s,done){review::reload(s,bytes)?;return Err(e);}s.track=track;s.dirty=true;std::result::Result::Ok(Some(n==0))
    })();
    match result{std::result::Result::Ok(Some(yes))=>s.status=if yes{"Change accepted. Undo history was cleared."}else{"Change rejected. Undo history was cleared."}.into(),std::result::Result::Ok(None)=>{},Err(e)=>s.status=e.to_string()}
}}

// ---- pictures from the clipboard
#[link(name="user32")]unsafe extern "system"{pub(super) fn OpenClipboard(h:HWND)->i32;pub(super) fn CloseClipboard()->i32;pub(super) fn GetClipboardData(f:u32)->*mut c_void;pub(super) fn IsClipboardFormatAvailable(f:u32)->i32;}
/// Text without its source formatting; a picture when there is no text.
pub(super) unsafe fn paste(s:&mut State){unsafe{
    let hwnd=GetParent(s.host);if let Some(r)=things::paste(hwnd,s){if let Err(e)=r{s.status=e.to_string();}return;}
    if IsClipboardFormatAvailable(13)==0&&IsClipboardFormatAvailable(2)!=0{match paste_picture(s.edit,pages::frame_width(here(s))){std::result::Result::Ok(())=>{s.dirty=true;s.status="Picture pasted.".into();},Err(e)=>s.status=e.to_string()}}else{send(s.edit,EM_PASTESPECIAL,13,0);}
}}
pub(super) unsafe fn clipboard_text(h:HWND)->Option<String>{unsafe{
    if OpenClipboard(h)==0{return None;}let d=GetClipboardData(13);let t=if d.is_null(){None}else{let p=windows_sys::Win32::System::Memory::GlobalLock(d) as *const u16;if p.is_null(){None}else{let n=(windows_sys::Win32::System::Memory::GlobalSize(d)/2).min(2_000_000);let v=std::slice::from_raw_parts(p,n);let t=String::from_utf16_lossy(&v[..v.iter().position(|u|*u==0).unwrap_or(n)]);windows_sys::Win32::System::Memory::GlobalUnlock(d);Some(t)}};CloseClipboard();t
}}
pub(super) unsafe fn paste_picture(edit:HWND,max:i32)->io::Result<()>{unsafe{let img=docx::Image::new(clipboard_picture(edit)?,max)?;let end=selection(edit).max;select_range(edit,end,end);insert_picture(edit,img)}}
/// The picture on the clipboard as a PNG file.
pub(super) unsafe fn clipboard_picture(edit:HWND)->io::Result<Vec<u8>>{unsafe{
    if IsClipboardFormatAvailable(2)==0{return Err(io::Error::other("The clipboard does not contain a picture."));}if OpenClipboard(edit)==0{return Err(io::Error::other("The clipboard is in use by another program."));}
    let img=bitmap_image(GetClipboardData(2) as HBITMAP);CloseClipboard();file_menu::png(&img?)
}}
unsafe fn bitmap_image(b:HBITMAP)->io::Result<crate::pdf_export::PageImage>{unsafe{
    let mut m:BITMAP=std::mem::zeroed();if b.is_null()||GetObjectW(b,std::mem::size_of::<BITMAP>() as i32,&mut m as *mut _ as *mut c_void)==0||m.bmWidth<=0||m.bmHeight==0{return Err(io::Error::other("This picture cannot be read."));}
    let (w,h)=(m.bmWidth,m.bmHeight.abs());if w as i64*h as i64>20_000_000{return Err(io::Error::other("This picture is too large."));}let mut bi=bitmap_info(w,h);let mut bgra=vec![0u8;w as usize*h as usize*4];
    let dc=GetDC(null_mut());let n=GetDIBits(dc,b,0,h as u32,bgra.as_mut_ptr() as *mut c_void,&mut bi,DIB_RGB_COLORS);ReleaseDC(null_mut(),dc);if n!=h{return Err(io::Error::other("This picture cannot be read."));}std::result::Result::Ok(crate::pdf_export::PageImage{width:w as u32,height:h as u32,bgra})
}}
#[cfg(test)]#[test]fn bitmap_becomes_picture(){unsafe{
    let mut px=vec![0u8;40*30*4];for (i,p) in px.chunks_exact_mut(4).enumerate(){p[2]=200;p[1]=(i%40) as u8;}let bi=bitmap_info(40,30);let dc=GetDC(null_mut());let b=CreateDIBitmap(dc,&bi.bmiHeader,CBM_INIT as u32,px.as_ptr() as *const c_void,&bi,DIB_RGB_COLORS);ReleaseDC(null_mut(),dc);
    let img=bitmap_image(b).unwrap();DeleteObject(b);assert_eq!((img.width,img.height),(40,30));assert_eq!(&img.bgra[4*41..4*41+3],&[0,1,200]);let h=create(null_mut(),false,None,false);let s=&mut *tabs::state(h);insert_picture(s.edit,docx::Image::new(file_menu::png(&img).unwrap(),9000).unwrap()).unwrap();assert!(extract(s.edit).unwrap().paragraphs[0].runs[0].style.image.is_some());
    command(h,s,Cmd::FilePage(file_menu::Page::Options));assert!(s.file_menu.open&&s.file_menu.page==file_menu::Page::Options,"the Options button works from the ribbon");s.dirty=false;DestroyWindow(h);
}}
// ---- template pictures
struct Pictures(HashMap<(usize,i32),(HBITMAP,i32)>);
impl Drop for Pictures{fn drop(&mut self){for b in self.0.values(){unsafe{DeleteObject(b.0);}}}}
thread_local!{static PICTURES:RefCell<Pictures>=RefCell::new(Pictures(HashMap::new()));}
/// The first page of a template, `width` pixels wide.
unsafe fn picture(n:usize,width:i32)->Option<(HBITMAP,i32)>{unsafe{
    if let Some(v)=PICTURES.with(|p|p.borrow().0.get(&(n,width)).copied()){return Some(v);}
    let d=crate::templates::build(n)?;if !rich_loaded(){return None;}
    let host=CreateWindowExW(0,wide("STATIC").as_ptr(),wide("").as_ptr(),WS_POPUP,0,0,600,800,null_mut(),null_mut(),GetModuleHandleW(null()),null());if host.is_null(){return None;}
    let edit=crate::text_control::create(host,WS_CHILD,0);if edit.is_null(){DestroyWindow(host);return None;}
    send(edit,EM_EXLIMITTEXT,0,MAX_TEXT as isize);let screen=GetDC(null_mut());let height=(width as i64*d.setup.height as i64/d.setup.width as i64) as i32;
    let bmp=load_document(edit,&d).ok().and_then(|_|{let p=pages::flow(edit,d.setup)?;// Drawn at about screen size and averaged down, so that small text and thin rules stay even.
        let z=(900/width.max(1)).clamp(3,6) as usize;let zi=z as i32;
        let img=recorded_page(edit,screen,d.setup,&p[..1],&d.parts,1,1).and_then(|r|r.image(screen,width*zi,height*zi)).ok()?;let (w,h)=(width as usize,height as usize);let mut small=vec![255u8;w*h*4];
        for y in 0..h{for x in 0..w{for k in 0..3{let mut sum=0u32;for dy in 0..z{for dx in 0..z{sum+=255-img.bgra[((y*z+dy)*w*z+x*z+dx)*4+k] as u32;}}small[(y*w+x)*4+k]=255-(sum*6/5/(z*z) as u32).min(255) as u8;}}}
        let bi=bitmap_info(width,height);let b=CreateDIBitmap(screen,&bi.bmiHeader,CBM_INIT as u32,small.as_ptr() as *const c_void,&bi,DIB_RGB_COLORS);(!b.is_null()).then_some(b)});
    ReleaseDC(null_mut(),screen);crate::font_map::clear(edit as usize);DestroyWindow(host);let v=(bmp?,height);
    PICTURES.with(|p|{let mut p=p.borrow_mut();if p.0.len()>90{for b in p.0.values(){DeleteObject(b.0);}p.0.clear();}p.0.insert((n,width),v);});Some(v)
}}
/// Paint a template page, cut off at `h`. None draws an empty sheet.
pub(super) fn sheet(c:&Canvas,x:i32,y:i32,w:i32,h:i32,template:Option<usize>,edge:u32){
    c.box_fill(x-1,y-1,w+2,h+2,edge,0);c.box_fill(x,y,w,h,WHITE,0);let Some(n)=template else{return};
    unsafe{if let Some((b,bh))=picture(n,c.s(w)){let r=c.rect(x,y,w,h);let mem=CreateCompatibleDC(c.dc);let old=SelectObject(mem,b);BitBlt(c.dc,r.left,r.top,r.right-r.left,bh.min(r.bottom-r.top),mem,0,0,SRCCOPY);SelectObject(mem,old);DeleteDC(mem);}}
}

#[cfg(test)]mod tests{use super::*;
#[test]fn text_becomes_a_table(){unsafe{let h=create(null_mut(),false,None,false);let s=&mut *tabs::state(h);load_document(s.edit,&Document::from_text("Before\nName, Qty\nPens, 4\nInk, 2\nAfter")).unwrap();select_range(s.edit,9,28);text_to_table(s.edit,&s.setup).unwrap();
    let d=extract(s.edit).unwrap();assert_eq!(d.tables.len(),1);let t=|r:usize,c:usize|d.tables[0].rows[r].cells[c].paragraphs[0].runs.iter().map(|r|r.text.as_str()).collect::<String>();assert_eq!([t(0,0),t(0,1),t(2,0),t(2,1)],["Name","Qty","Ink","2"]);assert!(d.plain().starts_with("Before")&&d.plain().contains("After"));
    let c=things::from_table("column",&d.tables[0]).unwrap();assert_eq!((c.cats.clone(),c.series[0].name.as_str(),c.series[0].vals.clone()),(vec!["Pens".to_owned(),"Ink".into()],"Qty",vec![Some(4.0),Some(2.0)]));let (b,_)=docx_output(s).unwrap();assert!(!b.is_empty());s.dirty=false;DestroyWindow(h);}}

#[test]fn envelopes_and_labels(){for kind in 0..5{let d=envelope_page(kind,"Ana Lee\r1 High Street\rLeeds");assert!(d.setup.valid());let bytes=docx::encode_docx(&d).unwrap();let p=std::env::temp_dir().join(format!("office-envelope-{}-{kind}.docx",std::process::id()));fs::write(&p,bytes).unwrap();let back=docx::read_docx(&p).unwrap();fs::remove_file(p).unwrap();assert_eq!((back.setup.width,back.setup.height),(d.setup.width,d.setup.height));assert_eq!(back.tables.len(),d.tables.len());}}
}
#[cfg(test)]#[test]fn template_pictures_have_text(){unsafe{for n in [0,4,7]{let (b,h)=picture(n,300).expect("picture");let mut bits=vec![0u8;(300*h*4) as usize];let mut bi=bitmap_info(300,h);let dc=GetDC(null_mut());GetDIBits(dc,b,0,h as u32,bits.as_mut_ptr() as *mut _,&mut bi,0);ReleaseDC(null_mut(),dc);assert!(bits.chunks_exact(4).filter(|p|p[0]<200).count()>200,"template {n}");}}}

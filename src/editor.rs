#[path="editor_protect.rs"] mod protect;
#[path="editor_file_menu.rs"] mod file_menu;
#[path="editor_advanced.rs"] mod advanced;
#[path="editor_ribbon.rs"] mod ribbon;
#[path="editor_rulers.rs"] mod rulers;
#[path="editor_presets.rs"] mod presets;
#[path="editor_popup.rs"] mod dropdown;
#[path="editor_pages.rs"] mod pages;
#[path="editor_frame.rs"] pub(super) mod frame;
#[path="editor_tabs.rs"] mod tabs;
#[path="editor_extras.rs"] mod extras;
#[path="editor_review.rs"] mod review;
#[path="editor_objects.rs"] mod things;
#[path="editor_tables.rs"] mod grid_ui;
#[path="editor_form.rs"] mod forms;
#[path="editor_words.rs"] mod words;
#[path="editor_voice.rs"] mod voice;
#[path="editor_fields.rs"] mod fields;
#[path="editor_slides.rs"] mod slides;
#[path="editor_paras.rs"] mod paras;
#[path="editor_heads.rs"] mod hf;
#[path="editor_sheets.rs"] mod sheets;
#[path="editor_pdf.rs"] mod pdfs;

use super::*;

use crate::docx::{self,Document,Paragraph,Table,Row,Cell,ListKind,Run,Style,Script,Align,Spacing,PageSetup,PageParts,Numbering,PartAlign,MAX_TEXT};
use std::{fs,io,ffi::c_void};
const EM_SETMODIFY:u32=0x00b9;const EM_EMPTYUNDOBUFFER:u32=0x00cd;const EM_SETRECT:u32=0x00b3;const EM_UNDO:u32=0x00c7;
const EM_EXGETSEL:u32=WM_USER+52;const EM_EXLIMITTEXT:u32=WM_USER+53;const EM_EXSETSEL:u32=WM_USER+55;
const EM_GETCHARFORMAT:u32=WM_USER+58;const EM_GETPARAFORMAT:u32=WM_USER+61;const EM_SETBKGNDCOLOR:u32=WM_USER+67;
const EM_SETCHARFORMAT:u32=WM_USER+68;const EM_SETEVENTMASK:u32=WM_USER+69;const EM_SETPARAFORMAT:u32=WM_USER+71;
const EM_STREAMIN:u32=WM_USER+73;const EM_STREAMOUT:u32=WM_USER+74;const EM_SETUNDOLIMIT:u32=WM_USER+82;const EM_REDO:u32=WM_USER+84;
const EM_GETTEXTEX:u32=WM_USER+94;const EM_GETTEXTLENGTHEX:u32=WM_USER+95;const EM_PASTESPECIAL:u32=WM_USER+64;
const CFM_STRIKE:u32=8;const CFM_BOLD:u32=1;const CFM_ITALIC:u32=2;const CFM_UNDERLINE:u32=4;const CFM_SIZE:u32=0x80000000;const CFM_FACE:u32=0x20000000;const CFM_COLOR:u32=0x40000000;
const CFM_BACKCOLOR:u32=0x04000000;const CFM_SCRIPT:u32=0x00030000;const FORMAT_MASK:u32=CFM_BACKCOLOR|CFM_SCRIPT|CFM_BOLD|CFM_ITALIC|CFM_UNDERLINE|CFM_STRIKE|CFM_SIZE|CFM_FACE|CFM_COLOR;
#[repr(C)]#[derive(Clone,Copy)]struct Range{min:i32,max:i32}
#[repr(C)]struct CharFormat{size:u32,mask:u32,effects:u32,height:i32,offset:i32,color:u32,charset:u8,pitch:u8,face:[u16;32],weight:u16,spacing:i16,background:u32,lcid:u32,cookie:u32,style:i16,kerning:u16,underline_type:u8,animation:u8,author:u8,underline_color:u8}
#[repr(C)]struct ParaFormat{size:u32,mask:u32,numbering:u16,reserved:u16,start:i32,right:i32,offset:i32,alignment:u16,count:i16,tabs:[i32;32],before:i32,after:i32,line:i32,style:i16,line_rule:u8,outline:u8,shading_weight:u16,shading_style:u16,numbering_start:u16,numbering_style:u16,numbering_tab:u16,border_space:u16,border_width:u16,borders:u16}
#[repr(C,packed(4))]struct GetText{cb:u32,flags:u32,codepage:u32,default_char:*const u8,used:*mut i32}
#[repr(C)]struct GetLen{flags:u32,codepage:u32}
#[repr(C,packed(4))]struct EditStream{cookie:usize,error:u32,callback:Option<unsafe extern "system" fn(usize,*mut u8,i32,*mut i32)->u32>}
struct ReadStream<'a>{bytes:&'a[u8],pos:usize}
unsafe extern "system" fn read_cb(cookie:usize,buf:*mut u8,count:i32,written:*mut i32)->u32{unsafe{let s=&mut *(cookie as *mut ReadStream);let n=(count.max(0) as usize).min(s.bytes.len()-s.pos);std::ptr::copy_nonoverlapping(s.bytes.as_ptr().add(s.pos),buf,n);s.pos+=n;*written=n as i32;0}}
unsafe extern "system" fn write_cb(cookie:usize,buf:*mut u8,count:i32,written:*mut i32)->u32{unsafe{let v=&mut *(cookie as *mut Vec<u8>);let n=count.max(0) as usize;if v.len()+n>16*1024*1024{*written=0;return 1;}v.extend_from_slice(std::slice::from_raw_parts(buf,n));*written=n as i32;0}}
fn cf()->CharFormat{let mut c:CharFormat=unsafe{std::mem::zeroed()};c.size=std::mem::size_of::<CharFormat>() as u32;c}
fn pf()->ParaFormat{let mut p:ParaFormat=unsafe{std::mem::zeroed()};p.size=std::mem::size_of::<ParaFormat>() as u32;p}
unsafe fn send(h:HWND,msg:u32,w:usize,l:isize)->isize{unsafe{SendMessageW(h,msg,w,l)}}
unsafe fn selection(h:HWND)->Range{let mut r=Range{min:0,max:0};unsafe{send(h,EM_EXGETSEL,0,&mut r as *mut _ as isize);}r}
unsafe fn select_range(h:HWND,min:i32,max:i32){let r=Range{min,max};unsafe{send(h,EM_EXSETSEL,0,&r as *const _ as isize);}}
unsafe fn char_fmt(h:HWND)->CharFormat{let mut c=cf();unsafe{send(h,EM_GETCHARFORMAT,1,&mut c as *mut _ as isize);}c}
fn from_cf(c:&CharFormat)->Style{let name=String::from_utf16_lossy(&c.face).trim_end_matches('\0').to_string();Style{field:None,bold:c.effects&1!=0,italic:c.effects&2!=0,underline:c.effects&4!=0,strike:c.effects&8!=0,background:if c.effects&CFM_BACKCOLOR!=0{None}else{Some(rgb(c.background)&0xffffff)},image:None,link:None,script:match c.effects&CFM_SCRIPT{0x10000=>Script::Sub,0x20000=>Script::Super,_=>Script::Normal},size:(c.height/10).clamp(12,192) as u16,font:if name.is_empty(){"Calibri".into()}else{name},script_fonts:docx::ScriptFonts::default(),color:if c.effects&CFM_COLOR!=0{0}else{rgb(c.color)&0xffffff}}}
unsafe fn stream_in(h:HWND,bytes:&[u8])->io::Result<()>{unsafe{if let Some(c)=crate::text_control::core(h){let d=from_rtf(h,bytes)?;c.load(&d);return std::result::Result::Ok(());}}crate::font_map::clear(h as usize);let mut data=ReadStream{bytes,pos:0};let mut s=EditStream{cookie:&mut data as *mut _ as usize,error:0,callback:Some(read_cb)};unsafe{send(h,EM_STREAMIN,2,&mut s as *mut _ as isize);}if s.error!=0{Err(io::Error::other("Rich text could not be loaded"))}else{std::result::Result::Ok(())}}
/// The Windows control still reads and writes rich text; it never shows any.
unsafe fn from_rtf(_:HWND,bytes:&[u8])->io::Result<Document>{unsafe{
 if !rich_loaded(){return Err(io::Error::other("Rich text is not available."));}
 let e=CreateWindowExW(0,wide("RICHEDIT50W").as_ptr(),wide("").as_ptr(),WS_CHILD|ES_MULTILINE as u32|ES_AUTOVSCROLL as u32|8,0,0,100,100,HWND_MESSAGE,null_mut(),GetModuleHandleW(null()),null());
 if e.is_null(){return Err(io::Error::other("Rich text could not be read."));}send(e,EM_EXLIMITTEXT,0,MAX_TEXT as isize);
 let r=stream_in(e,bytes).and_then(|_|extract(e));crate::font_map::clear(e as usize);DestroyWindow(e);r
}}
/// Put part of a document at the cursor.
unsafe fn insert_doc(edit:HWND,d:&Document)->io::Result<()>{unsafe{
 let Some(c)=crate::text_control::core(edit) else{return rtf_insert(edit,&docx::to_rtf(d))};c.insert(d);crate::text_control::report(edit);std::result::Result::Ok(())
}}
unsafe fn load_document(h:HWND,d:&Document)->io::Result<()>{unsafe{
 if let Some(c)=crate::text_control::core(h){c.load(d);if c.s.len()>MAX_TEXT{c.load(&Document::from_text(""));return Err(io::Error::other("Document exceeds 500,000 UTF-16 characters"));}crate::text_control::report(h);return std::result::Result::Ok(());}
 let bytes=docx::to_rtf(d);
 // Check logical projection before touching the live text. A native import
 // failure on the live control is guarded so DOCX extraction cannot silently
 // save renderer-selected fonts.
 let probe=CreateWindowExW(0,wide("RICHEDIT50W").as_ptr(),wide("").as_ptr(),WS_CHILD|ES_MULTILINE as u32|ES_AUTOVSCROLL as u32|8,0,0,100,100,GetParent(h),null_mut(),GetModuleHandleW(null()),null());
 if probe.is_null(){return Err(io::Error::other("Cannot validate authored font mapping."));}
 send(probe,EM_EXLIMITTEXT,0,MAX_TEXT as isize);
 let checked=stream_in(probe,&bytes).and_then(|_|raw_units(probe)).and_then(|raw|crate::font_map::Ledger::new(d,raw).map(|_|()));
 DestroyWindow(probe);checked?;
 if let Err(e)=stream_in(h,&bytes){crate::font_map::block(h as usize);return Err(e);}
 match raw_units(h){std::result::Result::Ok(raw)=>crate::font_map::set(h as usize,d,raw),Err(e)=>{crate::font_map::block(h as usize);Err(e)}}
}}
unsafe fn stream_out(h:HWND)->io::Result<Vec<u8>>{unsafe{if let Some(c)=crate::text_control::core(h){return std::result::Result::Ok(docx::to_rtf(&c.s.document()));}}let mut bytes=Vec::new();let mut s=EditStream{cookie:&mut bytes as *mut _ as usize,error:0,callback:Some(write_cb)};unsafe{send(h,EM_STREAMOUT,2,&mut s as *mut _ as isize);}if s.error!=0{Err(io::Error::other("Rich text could not be saved"))}else{std::result::Result::Ok(bytes)}}
unsafe fn text_units(h:HWND)->io::Result<Vec<u16>>{unsafe{
    if let Some(c)=crate::text_control::core(h){return std::result::Result::Ok(c.s.units.clone());}
    let l=GetLen{flags:2|8,codepage:1200};let len=send(h,EM_GETTEXTLENGTHEX,&l as *const _ as usize,0);
    if len<0||len as usize>MAX_TEXT{return Err(io::Error::other("Document exceeds 500,000 UTF-16 characters"));}
    let mut out=vec![0u16;len as usize+2];let g=GetText{cb:(out.len()*2) as u32,flags:0,codepage:1200,default_char:null(),used:null_mut()};
    let n=send(h,EM_GETTEXTEX,&g as *const _ as usize,out.as_mut_ptr() as isize);
    if n<0||n as usize>=out.len(){return Err(io::Error::other("Unable to read document text"));}out.truncate(n as usize);std::result::Result::Ok(out)
}}
#[repr(C)]#[derive(Clone,Copy)]struct TableRowParams{cb_row:u8,cb_cell:u8,c_cell:u8,c_row:u8,margin:i32,indent:i32,height:i32,flags:u32,cp_start:i32,level:u8,i_cell:u8}
#[repr(C)]#[derive(Clone,Copy)]struct TableCellParams{width:i32,flags:u16,shading:u16,borders:[i16;4],colors:[u32;6]}
fn row_params(cp:i32,rows:u8,cols:u8)->TableRowParams{TableRowParams{cb_row:std::mem::size_of::<TableRowParams>() as u8,cb_cell:std::mem::size_of::<TableCellParams>() as u8,c_cell:cols,c_row:rows,margin:108,indent:0,height:0,flags:1,cp_start:cp,level:0,i_cell:0}}
fn cell_params(width:i32)->TableCellParams{TableCellParams{width,flags:0,shading:0,borders:[10;4],colors:[0;6]}}
unsafe fn raw_units(h:HWND)->io::Result<Vec<u16>>{unsafe{
    if let Some(c)=crate::text_control::core(h){return std::result::Result::Ok(c.s.units.clone());}
    let mut out=vec![0u16;MAX_TEXT+2];let g=GetText{cb:(out.len()*2) as u32,flags:4,codepage:1200,default_char:null(),used:null_mut()};
    let n=send(h,EM_GETTEXTEX,&g as *const _ as usize,out.as_mut_ptr() as isize);
    if n<0||n as usize>MAX_TEXT{return Err(io::Error::other("Raw document exceeds supported text limit"));}
    out.truncate(n as usize);std::result::Result::Ok(out)
}}
unsafe fn row_cells(h:HWND,cp:i32,count:usize)->io::Result<Vec<(i32,docx::CellLook)>>{unsafe{
    let mut row=row_params(cp,1,count as u8);let mut cells=vec![cell_params(0);count];
    let r=send(h,WM_USER+265,&mut row as *mut _ as usize,cells.as_mut_ptr() as isize);
    if r<0||row.c_cell as usize!=count||row.level>1||cells.iter().any(|c|c.width<240||c.flags&0x70!=0){return Err(io::Error::other("Cannot export nested or merged table rows to DOCX; save as RTF instead."));}
    std::result::Result::Ok(cells.iter().map(|c|(c.width.clamp(240,24000),docx::CellLook{fill:(c.shading>0||c.colors[4]>>24==0&&c.colors[4]!=0xffffff).then_some(rgb(c.colors[4])&0xffffff),edges:(c.borders[1]>0) as u8|((c.borders[0]>0) as u8)<<1|((c.borders[3]>0) as u8)<<2|((c.borders[2]>0) as u8)<<3,valign:(c.flags&3).min(2) as u8,down:if c.flags&4!=0{1}else if c.flags&8!=0{2}else{0}})).collect())
}}
unsafe fn insert_table(h:HWND,rows:u8,cols:u8,width:i32)->io::Result<()>{unsafe{
    let old=selection(h);if old.min!=old.max{return Err(io::Error::other("Place the cursor at the insertion point without selecting text."));}
    let raw=raw_units(h)?;let mut depth=0;for &u in raw.iter().take(old.min.max(0) as usize){if u==65529{depth+=1;}else if u==65531{depth-=1;}}
    if depth>0{return Err(io::Error::other("Nested tables are not supported."));}
    // The control's own command paints new cells black, so the table comes in like one from a file.
    let mut q=docx::Paragraph::default();if let Some(d)=extract(h).ok(){let n=raw.iter().take(old.min.max(0) as usize).fold((0,0),|(n,t),u|match u{65529=>(n,t+1),65531=>(n,t-1),13 if t==0=>(n+1,t),_=>(n,t)}).0;if let Some(p)=d.paragraphs.get(n){q.spacing=docx::Spacing{left:0,right:0,first:0,..p.spacing};}}
    let one=(width/cols as i32).max(240);let cell=docx::Cell{width:one,look:docx::CellLook::default(),paragraphs:vec![q]};let t=docx::Table{at:0,rows:vec![docx::Row{head:false,cells:vec![cell;cols as usize]};rows as usize]};
    insert_doc(h,&Document{tables:vec![t],paragraphs:vec![],..Document::default()})?;
    if !raw_units(h)?.contains(&65529){return Err(io::Error::other("Table insertion was not accepted."));}
    std::result::Result::Ok(())
}}
#[derive(Clone,Copy)]struct ActiveRow{start:usize}
unsafe fn active_row(h:HWND)->io::Result<ActiveRow>{unsafe{
 let sel=selection(h);if sel.min!=sel.max{return Err(io::Error::other("Place the cursor in one table cell."));}
 let raw=raw_units(h)?;let cp=sel.min.max(0) as usize;
 let start=raw[..cp.min(raw.len())].iter().rposition(|&u|matches!(u,65529|65531)).filter(|&i|raw[i]==65529).ok_or_else(||io::Error::other("Place the cursor in a table cell."))?;
 let end=raw[start+1..].iter().position(|&u|matches!(u,65529|65531)).map(|i|start+1+i).filter(|&i|raw[i]==65531&&raw.get(i+1)==Some(&13)).ok_or_else(||io::Error::other("Unsupported table structure."))?;
 if cp<=start+1||cp>end{return Err(io::Error::other("Place the cursor in a table cell."));}
 let cols=raw[start+2..end].iter().filter(|&&u|u==7).count();if cols==0||cols>32{return Err(io::Error::other("Unsupported column count."));}
 std::result::Result::Ok(ActiveRow{start})
}}
fn heading_level(style:i16)->u8{if (-10..=-2).contains(&style){(-style-1) as u8}else{0}}
unsafe fn apply_heading(edit:HWND,n:usize){unsafe{
 let old=selection(edit);let units=raw_units(edit).unwrap_or_default();let start=(0..old.min.max(0) as usize).rev().find(|&i|units.get(i).is_some_and(|u|matches!(*u,13|7|65529|65531))).map(|i|i+1).unwrap_or(0);
 let end=(old.max.max(0) as usize..units.len()).find(|&i|matches!(units[i],13|7|65529|65531)).unwrap_or(units.len());select_range(edit,start as i32,end as i32);
 let level=if n<2{0}else{(n-1).min(9) as u8};let mut p=pf();p.mask=0x400;p.style=-(level as i16)-1;send(edit,EM_SETPARAFORMAT,0,&p as *const _ as isize);
 let mut f=cf();f.mask=CFM_SIZE|CFM_BOLD;f.height=[240,640,480,360,280,260,240,240,220,220,200][n.min(10)];f.effects=if n==0{0}else{CFM_BOLD};send(edit,EM_SETCHARFORMAT,1,&f as *const _ as isize);
 let mut p=pf();p.mask=0xc0;p.before=if n==0{0}else{240};p.after=if n==0{0}else{120};send(edit,EM_SETPARAFORMAT,0,&p as *const _ as isize);select_range(edit,old.min,old.max);
}}
#[derive(Clone,Debug)]struct OutlineEntry{start:i32,level:u8,text:String}
unsafe fn outline_entries(edit:HWND)->io::Result<Vec<OutlineEntry>>{unsafe{
 let raw=raw_units(edit)?;let old=selection(edit);send(edit,WM_SETREDRAW,0,0);
 let mut entries=Vec::new();let mut at=0;let mut scanned=0;
 while at<raw.len()&&scanned<20_000&&entries.len()<1000{
   if raw[at]==65529{while at<raw.len()&&raw[at]!=65531{at+=1;}at=(at+2).min(raw.len());continue;}
   let start=at;while at<raw.len()&&!matches!(raw[at],13|65529|65531|7){at+=1;}
   if at==start{at+=1;continue;}
   select_range(edit,start as i32,start as i32);let mut p=pf();send(edit,EM_GETPARAFORMAT,0,&mut p as *mut _ as isize);
   let level=heading_level(p.style);if level>0{let text=String::from_utf16_lossy(&raw[start..at]).replace(['\u{fffc}','\u{000b}','\t']," ");let text=text.trim();if !text.is_empty(){entries.push(OutlineEntry{start:start as i32,level,text:text.to_owned()});}}
   scanned+=1;if raw.get(at)==Some(&13){at+=1;}
 }
 select_range(edit,old.min,old.max);send(edit,WM_SETREDRAW,1,0);InvalidateRect(edit,null(),1);
 std::result::Result::Ok(entries)
}}
unsafe fn rtf_insert(edit:HWND,bytes:&[u8])->io::Result<()>{unsafe{
 if crate::text_control::core(edit).is_some(){let d=from_rtf(edit,bytes)?;return insert_doc(edit,&d);}
 let mut data=ReadStream{bytes,pos:0};let mut stream=EditStream{cookie:&mut data as *mut _ as usize,error:0,callback:Some(read_cb)};
 send(edit,EM_STREAMIN,2|0x8000,&mut stream as *mut _ as isize);if stream.error!=0{Err(io::Error::other("Contents insertion failed"))}else{std::result::Result::Ok(())}
}}
/// The contents list at the beginning of the text ends here.
unsafe fn old_contents(raw:&[u16],edit:HWND)->Option<i32>{unsafe{let head="Contents\r".encode_utf16().collect::<Vec<_>>();if !raw.starts_with(&head){return None;}let c=crate::text_control::core(edit)?;let mut at=head.len();while at<c.s.len(){let q=c.s.para_at(at);let f=c.s.format(q.end);if q.end>=c.s.len()||!f.tabs.iter().any(|t|t.kind==2&&t.lead==1)||!c.s.units[q.clone()].contains(&9){break;}at=q.end+1;}(at>head.len()).then_some(at as i32)}}
fn contents_doc(entries:&[OutlineEntry],pages:&[Option<usize>],wide:i32)->Document{
 let mut d=Document::default();let mut title=Document::from_text("Contents").paragraphs.remove(0);title.runs[0].style=Style{bold:true,size:44,color:0x154d86,..Style::default()};title.spacing.after=240;d.paragraphs.push(title);
 for (i,entry) in entries.iter().enumerate(){
   let text=entry.text.split_whitespace().collect::<Vec<_>>().join(" ");let page=pages.get(i).copied().flatten().map_or_else(||"?".into(),|n|n.to_string());
   let mut p=Document::from_text(&format!("{text}\t{page}")).paragraphs.remove(0);let top=entry.level<=1;p.runs[0].style=Style{size:22,bold:top,..Style::default()};p.spacing.after=if top{80}else{40};p.spacing.left=280*(entry.level.saturating_sub(1).min(8) as i32);p.spacing.right=0;p.tabs=vec![docx::Tab{at:wide,kind:2,lead:1}];d.paragraphs.push(p);
 }d.paragraphs.push(Paragraph::default());d
}
/// Width of the text where the document begins.
unsafe fn here_paper(edit:HWND,last:PageSetup)->i32{unsafe{let p=crate::text_control::core(edit).and_then(|c|{c.layout();(c.sections.len()>1).then(||c.sections[0].setup)}).unwrap_or(last);pages::frame_width(p)}}
unsafe fn insert_contents(edit:HWND,setup:PageSetup)->io::Result<usize>{unsafe{
 let entries=outline_entries(edit)?;if entries.is_empty(){return Err(io::Error::other("Apply Heading 1–9 styles before inserting contents."));}if entries.len()>2000{return Err(io::Error::other("Contents supports at most 2,000 headings."));}
 let raw=raw_units(edit)?;if raw.first()==Some(&65529){return Err(io::Error::other("Insert a body paragraph before the first table."));}
 // A list from before makes room for the new one, and both keep the blank line behind them.
 let old=old_contents(&raw,edit);let wide=here_paper(edit,setup);let put=|e:HWND,d:&Document|->io::Result<()>{select_range(e,0,old.unwrap_or(0));let mut d=d.clone();if old.is_none()&&raw.first()!=Some(&13){let n=d.paragraphs.len();d.paragraphs[n-1].page_break_before=false;}insert_doc(e,&d)};
 // Simulate the exact insertion on a hidden native control before touching the original.
 let parent=GetParent(edit);let scratch=crate::text_control::create(parent,WS_CHILD,0);
 if scratch.is_null(){return Err(io::Error::other("Could not create temporary layout control."));}
 let result=(||{
   send(scratch,EM_EXLIMITTEXT,0,MAX_TEXT as isize);load_document(scratch,&extract(edit)?)?;
   let provisional=contents_doc(&entries,&[],wide);put(scratch,&provisional)?;
   let shifted=outline_entries(scratch)?;if shifted.len()!=entries.len()||!shifted.iter().zip(&entries).all(|(a,b)|a.text==b.text&&a.level==b.level){return Err(io::Error::other("Contents couldn't preserve heading structure."));}
   let dc=GetDC(null_mut());if dc.is_null(){return Err(io::Error::other("Cannot measure pages."));}let ranges=paginate(scratch,dc,setup);ReleaseDC(null_mut(),dc);
   let nums:Vec<_>=shifted.iter().map(|h|ranges.iter().position(|r|h.start>=r.min&&h.start<r.max).map(|p|p+1)).collect();
   if nums.iter().any(Option::is_none){return Err(io::Error::other("Could not measure all headings."));}
   let final_doc=contents_doc(&entries,&nums,wide);
   // Check final layout with the real numbers before editing the document.
   load_document(scratch,&extract(edit)?)?;put(scratch,&final_doc)?;let check=outline_entries(scratch)?;
   let dc=GetDC(null_mut());if dc.is_null(){return Err(io::Error::other("Cannot measure pages."));}let ranges=paginate(scratch,dc,setup);ReleaseDC(null_mut(),dc);
   let verified:Vec<_>=check.iter().map(|h|ranges.iter().position(|r|h.start>=r.min&&h.start<r.max).map(|p|p+1)).collect();
   if check.len()!=entries.len()||nums!=verified||!check.iter().zip(&entries).all(|(a,b)|a.text==b.text&&a.level==b.level){return Err(io::Error::other("Contents pagination changed; no document changes made."));}
   put(edit,&final_doc)?;std::result::Result::Ok(entries.len())
 })();DestroyWindow(scratch);result
}}
unsafe fn insert_link(edit:HWND,label:&str,url:&str)->io::Result<()>{unsafe{
 if !docx::valid_url(url)||url.len()>255||label.encode_utf16().count()>255||label.chars().any(|c|c.is_control()||c=='\u{fffc}'){return Err(io::Error::other("Enter an HTTP(S) URL and an optional single-line label (255 characters each)."));}
 let old=selection(edit);let raw=raw_units(edit)?;if old.min<0||old.max<old.min||old.max as usize>raw.len()||raw[old.min as usize..old.max as usize].iter().any(|u|matches!(*u,13|7|65529|65531|65532)){return Err(io::Error::other("Select one line without tables or pictures."));}
 let prefix=if label.trim().is_empty()||label==url{String::new()}else{format!("{} ",label.trim())};let suffix=if raw.get(old.max as usize).is_some_and(|u|matches!(*u,9|13|32)){""}else{" "};let text=format!("{prefix}{url}{suffix}");let mut d=Document::from_text(&text);let mut base=from_cf(&char_fmt(edit));base.link=None;let mut st=base.clone();st.color=0x0a6cff;st.underline=true;let p=&mut d.paragraphs[0];p.runs.clear();if !prefix.is_empty(){p.runs.push(Run{text:prefix,style:base.clone()});}p.runs.push(Run{text:url.into(),style:st});if !suffix.is_empty(){p.runs.push(Run{text:suffix.into(),style:base});}
 insert_doc(edit,&d)?;std::result::Result::Ok(())
}}
unsafe fn extract(h:HWND)->io::Result<Document>{unsafe{if let Some(c)=crate::text_control::core(h){return std::result::Result::Ok(c.s.document());}extract_with(h,crate::text_object::Reader::new(h))}}
/// `reader` None uses selection messages, which are far slower but equivalent.
unsafe fn extract_with(h:HWND,reader:Option<crate::text_object::Reader>)->io::Result<Document>{unsafe{
    let units=raw_units(h)?;if crate::font_map::has(h as usize){crate::font_map::sync(h as usize,units.clone());}let authored=crate::font_map::view(h as usize)?;let mut pictures=if units.contains(&65532){docx::pictures::rtf_images(&stream_out(h)?)?.into_iter()}else{Vec::new().into_iter()};let prev=selection(h);send(h,WM_SETREDRAW,0,0);
    let result=(||{
        let mut doc=Document::default();let mut total_runs=0;
        let mut extract_para=|start:usize,end:usize|->io::Result<Paragraph>{
            let mut p=pf();
            // Table paragraphs keep the message path: their marks are not plain ranges.
            if let Some(q)=reader.as_ref().and_then(|r|r.para(start)){
                p.alignment=match q.align{2=>3,3=>2,v=>v as u16};p.before=q.before;p.after=q.after;p.line_rule=q.rule as u8;p.line=q.line;p.start=q.left+q.first;p.offset=-q.first;p.right=q.right;p.numbering=q.list as u16;p.style=q.style as i16;p.reserved=q.keep|if q.page_break{8}else{0};
            }else{select_range(h,start as i32,start as i32);send(h,EM_GETPARAFORMAT,0,&mut p as *mut _ as isize);}
            let align=match p.alignment{2=>Align::Right,3=>Align::Center,4=>Align::Justify,_=>Align::Left};let mut spacing=Spacing{before:p.before.max(0),after:p.after.max(0),line:match p.line_rule{1=>360,2=>480,5=>(p.line*12).clamp(120,720),_=>240},left:(p.start+p.offset).clamp(0,5760),right:p.right.clamp(0,5760),first:(-p.offset).clamp(-5760,5760)};if p.numbering!=0&&(spacing.left,spacing.right,spacing.first)==(720,0,-360){spacing.left=0;spacing.first=0;}let mut para=Paragraph{slide:None,section:None,level:0,num:None,tabs:vec![],band:Default::default(),kin:0,align,runs:vec![],spacing,page_break_before:p.reserved&8!=0,list:match p.numbering{1=>ListKind::Bullet,2=>ListKind::Decimal,_=>ListKind::None},heading:heading_level(p.style),keep:(p.reserved&6) as u8};
            let mut at=start;
            while at<end{if units[at]==65532{let img=pictures.next().ok_or_else(||io::Error::other("Unsupported embedded object; cannot save to DOCX."))?;para.runs.push(Run{text:"\u{fffc}".into(),style:Style{image:Some(img),..Style::default()}});at+=1;continue;}let end=units[at..end].iter().position(|&u|u==65532).map(|n|at+n).unwrap_or(end);let end=authored.as_ref().map(|v|v.end(at,end)).unwrap_or(end);
                if let Some(c)=reader.as_ref().and_then(|r|r.chars(at,end)){
                    let mut style=Style{field:None,bold:c.bold,italic:c.italic,underline:c.underline,strike:c.strike,background:c.background.map(|v|rgb(v)&0xffffff),image:None,link:None,script:match c.script{1=>Script::Super,-1=>Script::Sub,_=>Script::Normal},size:c.half_points.clamp(12,192) as u16,font:if c.face.is_empty(){"Calibri".into()}else{c.face},script_fonts:docx::ScriptFonts::default(),color:c.color.map_or(0,|v|rgb(v)&0xffffff)};
                    if let Some(v)=&authored{v.style(at,&mut style);}
                    let stop=if c.end<end&&(0xdc00..=0xdfff).contains(&units[c.end]){c.end+1}else{c.end};
                    let text=String::from_utf16_lossy(&units[at..stop]).replace('\u{000b}',"\n");
                    match para.runs.last_mut(){Some(last) if last.style==style=>last.text.push_str(&text),_=>{para.runs.push(Run{text,style});total_runs+=1;}}
                    if total_runs>20_000{return Err(io::Error::other("Too many formatting runs; save as RTF instead."));}at=stop;continue;
                }
                let next=if (0xd800..=0xdbff).contains(&units[at])&&at+1<end{at+2}else{at+1};
                select_range(h,at as i32,next as i32);let mut style=from_cf(&char_fmt(h));if let Some(v)=&authored{v.style(at,&mut style);}
                let uniform=|e:usize|{select_range(h,at as i32,e as i32);let c=char_fmt(h);let mut measured=from_cf(&c);if let Some(v)=&authored{v.style(at,&mut measured);}c.mask&FORMAT_MASK==FORMAT_MASK&&measured==style};
                let stop=if uniform(end){end}else{let mut lo=next;let mut hi=end;while hi-lo>1{let mid=(lo+hi)/2;if uniform(mid){lo=mid;}else{hi=mid;}}if lo<end&&(0xdc00..=0xdfff).contains(&units[lo]){lo+1}else{lo}};
                let text=String::from_utf16_lossy(&units[at..stop]).replace('\u{000b}',"\n");
                if let Some(last)=para.runs.last_mut(){if last.style==style{last.text.push_str(&text);}else{para.runs.push(Run{text,style});}}else{para.runs.push(Run{text,style});}
                total_runs+=1;if total_runs>20_000{return Err(io::Error::other("Too many formatting runs; save as RTF instead."));}at=stop;
            }
            docx::mark_urls(&mut para);std::result::Result::Ok(para)
        };
        let mut i=0usize;let mut cells_total=0usize;
        while i<units.len(){
            if units[i]==65529{
                let mut table=Table{at:doc.paragraphs.len(),rows:vec![]};
                while i<units.len()&&units[i]==65529{
                    let row_start=i;if units.get(i+1)!=Some(&13){return Err(io::Error::other("Unexpected table row marker"));}
                    i+=2;let first_cell=i;let mut cells=Vec::new();let mut ps=Vec::new();let mut start=i;
                    while i<units.len()&&units[i]!=65531{
                        match units[i]{
                            65529=>return Err(io::Error::other("Nested table export is not supported.")),
                            13=>{ps.push(extract_para(start,i)?);start=i+1;},
                            7=>{ps.push(if units[start..i]==[0xffff]{Paragraph::default()}else{extract_para(start,i)?});cells.push(Cell{width:0,look:docx::CellLook::default(),paragraphs:std::mem::take(&mut ps)});cells_total+=1;start=i+1;if cells.len()>32||cells_total>4096{return Err(io::Error::other("Table exceeds export limit"));}},
                            _=>{}
                        }i+=1;
                    }
                    if cells.is_empty()||start!=i||!ps.is_empty()||units.get(i+1)!=Some(&13){return Err(io::Error::other("Unexpected table structure; save as RTF instead."));}
                    let widths=row_cells(h,first_cell as i32,cells.len()).or_else(|_|row_cells(h,row_start as i32,cells.len()))?;
                    for (c,width) in cells.iter_mut().zip(widths){(c.width,c.look)=width;}
                    table.rows.push(Row{head:false,cells});if table.rows.len()>200{return Err(io::Error::other("Table exceeds row limit"));}i+=2;
                }
                doc.tables.push(table);
            }else{
                let start=i;while i<units.len()&&units[i]!=13&&units[i]!=65529&&units[i]!=65531&&units[i]!=7{i+=1;}
                if i<units.len()&&units[i]!=13{return Err(io::Error::other("Unexpected structural marker; save as RTF instead."));}
                doc.paragraphs.push(extract_para(start,i)?);if i<units.len(){i+=1;}
            }
        }
        if units.last()==Some(&13)&&!units.get(units.len().saturating_sub(2)).is_some_and(|&u|u==65531)||units.is_empty(){doc.paragraphs.push(extract_para(units.len(),units.len())?);}
        if pictures.next().is_some(){return Err(io::Error::other("Picture data does not match document positions."));}
        std::result::Result::Ok(doc)
    })();select_range(h,prev.min,prev.max);send(h,WM_SETREDRAW,1,0);InvalidateRect(h,null(),1);result
}}

#[derive(Clone,Copy,PartialEq,Eq)]enum Cmd{Para(paras::Pa),Head(hf::Hd),Sl(slides::Sl),Sh(sheets::Sh),Pd(pdfs::Pf),Aloud,FullScreen,Case,WordCount,DateTime,SortText,Tick,AutoText,GoTo,FindCase,FindWord,Obj(things::Ob),Grid(grid_ui::Go),Equation,Diagram,TabPick(usize),TabClose(usize),TabNew,Separate,MergeAll,SideBySide,Together,ToolsLeft,ToolsRight,Across,Columns,Chart,TextBox,Envelope,Changes,Track,TrackAccept,TrackReject,Painter,Flow,BlankPage,Symbol,Caption,Position,ClearFormat,Header,Footer,Cut,Copy,PasteText,FileShare(usize),FileProtect,FileUnlock,FilePage(file_menu::Page),FileList(usize),FileRecent(usize),FileStar(usize),FileScroll(i32),FileCloseDoc,FileTheme,/// Something new: 0 document, 1 presentation, 2 spreadsheet, 3 PDF, and which one.
    Fresh(u8,usize),/// Everything ready-made of this kind, on the start screen.
    Shelf(u8),FileToggleRuler,FileResetZoom,FileExport(usize),Compare,Watermark,Note,Citation,Comment,Shape,MailMerge,Spell,Grammar,File,Tab(usize),StylePick(usize),StylePanel,StyleCapture,StyleReset,Ruler,ZoomIn,ZoomOut,ZoomMenu,Home,New,Open,Save,SaveAs,Undo,Redo,Bold,Italic,Underline,Strike,Effects,Font,Size,Left,Center,Right,Justify,Spacing,Indent,PageSetup,PageParts,PartsNumber,PartsAlign,PartsApply,PartsCancel,Link,LinkApply,LinkOpen,LinkCancel,Outline,OutlineJump(usize),OutlinePrev,OutlineNext,Contents,Preview,PrevPage,NextPage,Find,FindNext,ReplaceOne,ReplaceAll,Color,Picture,Table,PageBreak,Breaks,Form,List,Pdf,Print,Recover,Templates,TemplateBack,TemplateCategory(usize),TemplatePick(usize),TemplatePrev,TemplateNext,TemplateCustom,TemplateSave,Min,Max,Close}
struct State{/// The cell that was changed while formulas wait.
    sums:Option<usize>,/// Slides instead of a document.
    deck:Option<slides::Deck>,/// Cells instead of a document.
    /// The header or footer that is being edited.
    inner:Option<hf::Inner>,book:Option<sheets::Desk>,/// A PDF instead of a document.
    pdf:Option<pdfs::Desk>,narrow:bool,shift:i32,find_flags:u32,things:things::Things,view:pages::View,view_area:Option<Range>,tab_drag:Option<tabs::Drag>,name:String,track:bool,painter:Option<review::Painter>,origin:Option<docx::preserve::Origin>,save_note:String,layout_pending:bool,encrypted:bool,file_menu:file_menu::Menu,tab:usize,ruler:bool,margin_drag:Option<rulers::Drag>,style_panel:bool,presets:presets::Bank,zoom:i32,preview_zoom:i32,preview_scroll:i32,owner:HWND,edit:HWND,host:HWND,dark:bool,path:Option<PathBuf>,protected:Option<PathBuf>,dirty:bool,loading:bool,hits:Vec<(RECT,Cmd)>,hover:Option<Cmd>,status:String,words:usize,chars:usize,initial:Option<PathBuf>,setup:PageSetup,preview:bool,page:usize,pages:Vec<Range>,search:bool,link_panel:bool,link_selection:Range,find:HWND,replace:HWND,recovery:Option<PathBuf>,gallery:bool,template_category:usize,template_page:usize,template_search:HWND,parts:PageParts,parts_panel:bool,header_input:HWND,footer_input:HWND,draft_numbering:Numbering,draft_header_align:PartAlign,draft_footer_align:PartAlign,outline:bool,outline_dirty:bool,outline_page:usize,outline_entries:Vec<OutlineEntry>,outline_filter:HWND}
impl State{/// Cells or PDF pages, which have a view of their own.
    fn apart(&self)->bool{self.book.is_some()||self.pdf.is_some()}
    fn new(owner:HWND,dark:bool,path:Option<PathBuf>)->Self{Self{inner:None,sums:None,deck:None,book:None,pdf:None,narrow:false,shift:0,find_flags:0,things:things::Things::default(),view:pages::View::default(),view_area:None,tab_drag:None,name:"Untitled".into(),track:false,painter:None,origin:None,save_note:String::new(),layout_pending:false,encrypted:false,file_menu:file_menu::Menu::new(),tab:0,ruler:true,margin_drag:None,style_panel:false,presets:presets::Bank::load(),zoom:100,preview_zoom:0,preview_scroll:0,owner,edit:null_mut(),host:null_mut(),dark,path:None,protected:None,dirty:false,loading:true,hits:vec![],hover:None,status:String::new(),words:0,chars:0,initial:path,setup:PageSetup::default(),preview:false,page:0,pages:vec![],search:false,link_panel:false,link_selection:Range{min:0,max:0},find:null_mut(),replace:null_mut(),recovery:None,gallery:false,template_category:0,template_page:0,template_search:null_mut(),parts:PageParts::default(),parts_panel:false,header_input:null_mut(),footer_input:null_mut(),draft_numbering:Numbering::None,draft_header_align:PartAlign::Center,draft_footer_align:PartAlign::Center,outline:false,outline_dirty:true,outline_page:0,outline_entries:Vec::new(),outline_filter:null_mut()}}}
fn ext(p:&Path)->String{p.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()}
fn read_input(path:&Path)->io::Result<Vec<u8>>{
    match ext(path).as_str(){
        "docx"=>std::result::Result::Ok(docx::to_rtf(&docx::read_docx(path)?)),
        "txt"=>{if fs::metadata(path)?.len()>4*1024*1024{return Err(io::Error::other("Text file too large"));}let data=fs::read(path)?;if data.len()>4*1024*1024{return Err(io::Error::other("Text file too large"));}
            let text=if data.starts_with(&[0xff,0xfe])||data.starts_with(&[0xfe,0xff]){let le=data[0]==0xff;let v=data[2..].chunks_exact(2).map(|b|if le{u16::from_le_bytes([b[0],b[1]])}else{u16::from_be_bytes([b[0],b[1]])}).collect::<Vec<_>>();String::from_utf16(&v).map_err(io::Error::other)?}else{String::from_utf8(data.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(&data).to_vec()).map_err(io::Error::other)?};
            if text.encode_utf16().count()>MAX_TEXT{return Err(io::Error::other("Text file exceeds the prototype limit"));}std::result::Result::Ok(docx::to_rtf(&Document::from_text(&text)))},
        "rtf"=>{if fs::metadata(path)?.len()>12*1024*1024{return Err(io::Error::other("RTF file too large"));}let b=fs::read(path)?;if b.len()>12*1024*1024{return Err(io::Error::other("RTF file too large"));}
            let lower=String::from_utf8_lossy(&b).to_ascii_lowercase();if !lower.trim_start().starts_with("{\\rtf")||lower.contains("\\object")||lower.contains("\\objdata")||lower.contains("\\bin")||lower.contains("\\field"){return Err(io::Error::other("RTF with embedded objects, binary controls or fields is not supported."));}if lower.contains("\\pict"){let _=docx::pictures::rtf_images(&b)?;}std::result::Result::Ok(b)},
        _=>Err(io::Error::other("This version opens DOCX, RTF and UTF-8/UTF-16 TXT. Legacy DOC and ODT are planned."))
    }
}
/// Current document for DOCX output. A document opened from DOCX is written by
/// editing its original package, so content the control cannot hold survives.
unsafe fn docx_output(s:&mut State)->io::Result<(Vec<u8>,Document)>{unsafe{
    let d=hf::current(s)?;s.save_note.clear();
    if let Some(o)=&s.origin{match if s.track{o.merge_tracked(&d,review::AUTHOR,&review::now())}else{o.merge(&d)}{
        std::result::Result::Ok(m)=>{s.save_note=m.warnings.join(" ");return std::result::Result::Ok((m.bytes,d));},
        Err(e)=>s.save_note=format!("Saved in simplified form; some original Word content was not kept ({e}).")
    }}
    let bytes=docx::encode_docx(&d)?;std::result::Result::Ok((bytes,d))
}}
/// Remember the package behind the document just loaded into the control.
unsafe fn adopt(s:&mut State,bytes:Vec<u8>)->io::Result<()>{unsafe{
    s.origin=None;let mut d=extract(s.edit)?;d.setup=s.setup;d.parts=s.parts.clone();s.origin=Some(docx::preserve::Origin::new(bytes,d)?);std::result::Result::Ok(())
}}
unsafe fn count(s:&mut State){if s.inner.is_some(){return;}if let std::result::Result::Ok(v)=unsafe{text_units(s.edit)}{s.chars=v.len();s.words=String::from_utf16_lossy(&v).split_whitespace().count();}}
unsafe fn open_input(s:&mut State,path:&Path)->io::Result<()>{
    let kind=ext(path);let owner=unsafe{GetParent(s.host)};
    match kind.as_str(){"pdf"=>return unsafe{pdfs::open(s,path)},"pptx"|"potx"|"ppsx"=>return unsafe{slides::open(s,path)},"ppt"|"odp"|"pptm"=>return Err(io::Error::other("Only .pptx, .potx and .ppsx presentations can be opened. Save this file as .pptx in the program it comes from.")),k if sheets::opens(k)=>return unsafe{sheets::open(s,path)},"xls"|"ods"|"xlsb"=>return Err(io::Error::other("Only .xlsx, .xlsm, .xltx and .csv workbooks can be opened. Save this file as .xlsx in the program it comes from.")),_=>{}}
    let mut package=None;let mut note=String::new();let mut track=false;
    let document=match kind.as_str(){
        "docx"|"rosx"=>{
            let bytes=if kind=="rosx"{unsafe{protect::unlock(owner,path)?}.ok_or_else(||io::Error::other("Unlock cancelled."))?}else{if fs::metadata(path)?.len()>100*1024*1024{return Err(io::Error::other("DOCX exceeds the 100 MB import limit"));}fs::read(path)?};
            let strict=bytes;let bytes=docx::preserve::normalize(&strict)?.into_owned();if bytes!=strict{note="Strict Open XML file: saving converts it to the standard Word format. ".into();}let opened=docx::preserve::open(&bytes)?;
            let (ins,del)=docx::preserve::revisions(&bytes);if ins+del>0{note+=&format!("Tracked changes: {ins} insertion(s), {del} deletion(s); deleted text is hidden. ");}track=docx::preserve::wants_tracking(&bytes);
            if opened.placeholders>0{note+=&format!("{} item(s) shown as \u{27e6}labels\u{27e7} are kept in the file. ",opened.placeholders);}
            if opened.hidden_parts{note.push_str("Original headers/footers are kept but not shown. ");}
            package=Some((bytes,opened.placeholders>0||opened.hidden_parts));Some(opened.document)
        },
        "odt"=>{if unsafe{MessageBoxW(owner,wide("Native ODT import supports basic text and styles only. Advanced formatting may be lost. Continue?").as_ptr(),wide("ODT import").as_ptr(),MB_YESNO|MB_DEFBUTTON2)}!=IDYES{return Err(io::Error::other("Import cancelled."));}Some(crate::odt::read(path)?)},
        "doc"=>{if unsafe{MessageBoxW(owner,wide("Use installed Microsoft Word for conversion? Close Word first. Layout may change.").as_ptr(),wide("External conversion").as_ptr(),MB_YESNO|MB_DEFBUTTON2)}!=IDYES{return Err(io::Error::other("Conversion cancelled."));}Some(crate::conversion::import(path)?)},
        _=>None
    };
    let (setup,parts)=if let Some(d)=document{s.loading=true;let result=unsafe{load_document(s.edit,&d)};s.loading=false;result?;(d.setup,d.parts)}else{let bytes=read_input(path)?;s.loading=true;let result=unsafe{stream_in(s.edit,&bytes)};s.loading=false;result?;(PageSetup::default(),PageParts::default())};
    slides::leave(s);sheets::leave(s);pdfs::leave(s);s.origin=None;s.track=false;s.painter=None;clear_snapshot(s);s.encrypted=kind=="rosx";s.parts=parts;s.setup=parts_geometry(setup,&s.parts);s.parts_panel=false;s.link_panel=false;s.search=false;s.outline_dirty=true;s.outline_page=0;s.preview=false;s.pages.clear();s.page=0;s.protected=Some(path.to_path_buf());s.status="Imported as an editable copy. Save As protects the original. Web links use visible addresses.".into();
    if s.encrypted{s.status="Unlocked in memory. Plaintext recovery disabled.".into();}s.path=Some(path.to_path_buf());s.dirty=false;unsafe{
        if let Some((bytes,required))=package{match adopt(s,bytes){
            std::result::Result::Ok(())=>{s.track=track;if !note.is_empty(){s.status=format!("{note}{}",s.status);}},
            // Labels would be saved as plain text without the original package.
            Err(e) if required=>{blank(s);return Err(io::Error::other(format!("This document contains content that cannot be preserved safely: {e}")));},
            Err(e)=>s.status=format!("Imported in simplified form; saving will not keep unsupported Word formatting ({e}). Save As protects the original.")
        }}
        send(s.edit,EM_SETMODIFY,0,0);send(s.edit,EM_EMPTYUNDOBUFFER,0,0);select_range(s.edit,0,0);count(s);}std::result::Result::Ok(())
}
unsafe fn authored_font(edit:HWND,name:&str){unsafe{let r=selection(edit);crate::font_map::assign(edit as usize,r.min.max(0)as usize,r.max.max(0)as usize,crate::font_map::FontSpec::named(name));}}
unsafe fn default_typing_font(edit:HWND){unsafe{let mut f=cf();f.mask=FORMAT_MASK;f.effects=CFM_BACKCOLOR|CFM_COLOR;f.height=240;for(d,v)in f.face.iter_mut().zip(wide("Calibri")){*d=v;}send(edit,EM_SETCHARFORMAT,0,&f as *const _ as isize);send(edit,EM_SETCHARFORMAT,1,&f as *const _ as isize);}}
unsafe fn blank(s:&mut State){slides::leave(s);sheets::leave(s);pdfs::leave(s);s.origin=None;s.track=false;s.painter=None;clear_snapshot(s);s.encrypted=false;s.loading=true;unsafe{load_document(s.edit,&Document::from_text("")).ok();default_typing_font(s.edit);send(s.edit,EM_EMPTYUNDOBUFFER,0,0);send(s.edit,EM_SETMODIFY,0,0);select_range(s.edit,0,0);}s.setup=PageSetup::default();s.parts=PageParts::default();s.parts_panel=false;s.link_panel=false;s.search=false;s.outline_dirty=true;s.outline_page=0;s.preview=false;s.page=0;s.pages.clear();s.path=None;s.protected=None;s.dirty=false;s.loading=false;s.status.clear();s.words=0;s.chars=0;}
unsafe fn dialog(hwnd:HWND,save:bool,initial:&str)->Option<PathBuf>{unsafe{
    let mut buf=vec![0u16;32768];if save{let name=wide(initial);let n=name.len().min(buf.len());buf[..n].copy_from_slice(&name[..n]);}
    let filter:Vec<u16>=if save{"Word document (*.docx)\0*.docx\0Rich text (*.rtf)\0*.rtf\0Plain text (*.txt)\0*.txt\0Web page (*.html)\0*.html\0\0"}else{"Supported files\0*.docx;*.pptx;*.potx;*.ppsx;*.xlsx;*.xlsm;*.xltx;*.xltm;*.csv;*.tsv;*.doc;*.odt;*.pdf;*.rosx;*.rtf;*.txt\0Word document (*.docx)\0*.docx\0PowerPoint presentation (*.pptx;*.potx;*.ppsx)\0*.pptx;*.potx;*.ppsx\0Workbook (*.xlsx;*.xlsm;*.xltx;*.csv;*.tsv)\0*.xlsx;*.xlsm;*.xltx;*.xltm;*.csv;*.tsv\0ODT (*.odt)\0*.odt\0Legacy DOC (*.doc)\0*.doc\0PDF (*.pdf)\0*.pdf\0Encrypted (*.rosx)\0*.rosx\0Rich text (*.rtf)\0*.rtf\0Plain text (*.txt)\0*.txt\0\0"}.encode_utf16().collect();
    let default=wide("docx");let mut o:OPENFILENAMEW=std::mem::zeroed();o.lStructSize=std::mem::size_of::<OPENFILENAMEW>() as u32;o.hwndOwner=hwnd;o.lpstrFilter=filter.as_ptr();o.nFilterIndex=1;o.lpstrFile=buf.as_mut_ptr();o.nMaxFile=buf.len() as u32;o.lpstrDefExt=default.as_ptr();o.Flags=OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER|if save{OFN_OVERWRITEPROMPT}else{OFN_FILEMUSTEXIST};
    if (if save{GetSaveFileNameW(&mut o)}else{GetOpenFileNameW(&mut o)})==0{return None;}
    use std::os::windows::ffi::OsStringExt;Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..buf.iter().position(|x|*x==0).unwrap_or(buf.len())])))
}}
unsafe fn picture_dialog(hwnd:HWND)->Option<PathBuf>{unsafe{protect::pick(hwnd,false,"","png","Pictures\0*.png;*.jpg;*.jpeg;*.jfif;*.gif;*.bmp;*.tif;*.tiff;*.ico;*.emf;*.wmf\0All files\0*.*\0\0")}}
#[cfg(test)]unsafe fn selected_picture(edit:HWND)->io::Result<Option<docx::Image>>{unsafe{
 let sel=selection(edit);let raw=raw_units(edit)?;let at=sel.min.max(0) as usize;
 if sel.max!=sel.min+1||raw.get(at)!=Some(&65532){return std::result::Result::Ok(None);}
 let idx=raw[..at].iter().filter(|&&u|u==65532).count();
 let images=docx::pictures::rtf_images(&stream_out(edit)?)?;
 std::result::Result::Ok(images.into_iter().nth(idx))
}}
#[cfg(test)]unsafe fn resize_picture(edit:HWND,max_width:i32,max_height:i32,percent:i32)->io::Result<()>{unsafe{
 let mut img=selected_picture(edit)?.ok_or_else(||io::Error::other("Select one picture first."))?;
 let sel=selection(edit);let count=raw_units(edit)?.iter().filter(|&&u|u==65532).count();
 let w=(max_width*percent/100).max(15);let scale=(w as f64/img.width as f64).min(max_height as f64/img.height as f64);
 img.width=(img.width as f64*scale).round().max(15.0) as i32;img.height=(img.height as f64*scale).round().max(15.0) as i32;
 let rtf=format!("{{\\rtf1\\ansi {}}}",docx::pictures::rtf_picture(&img)).into_bytes();let mut data=ReadStream{bytes:&rtf,pos:0};let mut stream=EditStream{cookie:&mut data as *mut _ as usize,error:0,callback:Some(read_cb)};
 send(edit,EM_STREAMIN,2|0x8000,&mut stream as *mut _ as isize);
 if stream.error!=0||raw_units(edit)?.iter().filter(|&&u|u==65532).count()!=count{return Err(io::Error::other("Picture resize was not accepted."));}
 select_range(edit,sel.min,sel.min+1);std::result::Result::Ok(())
}}
unsafe fn insert_picture(edit:HWND,img:docx::Image)->io::Result<()>{unsafe{
 let sel=selection(edit);if sel.min!=sel.max{return Err(io::Error::other("Place the cursor without selecting text."));}
 if raw_units(edit)?.iter().filter(|&&u|u==65532).count()>=docx::pictures::MAX_COUNT{return Err(io::Error::other("Picture limit reached."));}
 let mut d=Document::from_text("");d.paragraphs[0].runs.push(Run{text:"\u{fffc}".into(),style:Style{image:Some(img),..Style::default()}});insert_doc(edit,&d)
}}
unsafe fn template_dialog(hwnd:HWND,save:bool,dir:&Path)->Option<PathBuf>{unsafe{
    let mut buf=vec![0u16;32768];if save{let name=wide("My template.docx");buf[..name.len()].copy_from_slice(&name);}
    let filter:Vec<u16>=if save{"Document template copy (*.docx)\0*.docx\0\0"}else{"Word templates and documents (*.dotx;*.docx)\0*.dotx;*.docx\0\0"}.encode_utf16().collect();
    let folder=wide(&dir.to_string_lossy());let default=wide("docx");let mut o:OPENFILENAMEW=std::mem::zeroed();o.lStructSize=std::mem::size_of::<OPENFILENAMEW>() as u32;o.hwndOwner=hwnd;o.lpstrFilter=filter.as_ptr();o.nFilterIndex=1;o.lpstrFile=buf.as_mut_ptr();o.nMaxFile=buf.len() as u32;o.lpstrInitialDir=folder.as_ptr();o.lpstrDefExt=default.as_ptr();o.Flags=OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER|if save{OFN_OVERWRITEPROMPT}else{OFN_FILEMUSTEXIST};
    if (if save{GetSaveFileNameW(&mut o)}else{GetOpenFileNameW(&mut o)})==0{return None;}
    use std::os::windows::ffi::OsStringExt;Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..buf.iter().position(|x|*x==0).unwrap_or(buf.len())])))
}}
fn same_path(a:&Path,b:&Path)->bool{let canon=|p:&Path|fs::canonicalize(p).unwrap_or_else(|_|p.to_path_buf()).to_string_lossy().to_lowercase();canon(a)==canon(b)}
unsafe fn record(owner:HWND,path:&Path){unsafe{if owner.is_null(){file_menu::record_standalone(path);return;}let p=GetWindowLongPtrW(owner,GWLP_USERDATA) as *mut App;if !p.is_null(){(*p).history.record(path.to_path_buf());(*p).persist();(*p).start=0;InvalidateRect(owner,null(),0);}}}
unsafe fn save(hwnd:HWND,ptr:*mut State,force:bool)->bool{unsafe{if (*ptr).deck.is_some(){return slides::save(hwnd,ptr,force);}if (*ptr).book.is_some(){return sheets::save(hwnd,ptr,force);}if (*ptr).pdf.is_some(){return pdfs::save(hwnd,ptr,force);}if (*ptr).encrypted{return match protect::protect(hwnd,&mut *ptr){std::result::Result::Ok(v)=>v,Err(e)=>{MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Encrypted save").as_ptr(),MB_ICONERROR);false}};}
    let current=(*ptr).path.clone();let protected=(*ptr).protected.clone();
    let needs=force||current.is_none()||protected.is_some();
    let name=current.as_ref().and_then(|p|p.file_stem()).map(|p|format!("{}-edited.docx",p.to_string_lossy())).unwrap_or("Untitled.docx".into());
    let path=if needs{let Some(p)=dialog(hwnd,true,&name)else{return false;};p}else{current.unwrap()};
    if protected.as_ref().is_some_and(|p|same_path(p,&path)){(*ptr).status="Choose a different filename to protect the imported original.".into();InvalidateRect(hwnd,null(),0);return false;}
    let extension=ext(&path);if !["docx","rtf","txt","html"].contains(&extension.as_str()){(*ptr).status="Select DOCX, RTF, TXT or HTML.".into();InvalidateRect(hwnd,null(),0);return false;}
    if matches!(extension.as_str(),"rtf"|"txt")&&((*ptr).parts.has_header()||(*ptr).parts.has_footer()||(*ptr).setup.border){(*ptr).status="Use DOCX to preserve page borders, headers, footers and page numbers.".into();InvalidateRect(hwnd,null(),0);return false;}
    if extension=="txt"&&MessageBoxW(hwnd,wide("Plain text loses all formatting. Continue saving as TXT?").as_ptr(),wide("Save plain text").as_ptr(),MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2)!=IDYES{return false;}
    let edit=(*ptr).edit;let mut written=None;let bytes=match extension.as_str(){
        "html"=>extract(edit).map(|mut d|{d.parts=(*ptr).parts.clone();docx::to_html(&d)}),
        "docx"=>docx_output(&mut *ptr).map(|(b,d)|{written=Some((b.clone(),d));b}),
        "rtf"=>stream_out(edit),
        _=>text_units(edit).map(|u|String::from_utf16_lossy(&u).replace('\r',"\r\n").into_bytes())
    };
    match bytes.and_then(|b|docx::atomic_write(&path,&b)){
        std::result::Result::Ok(())=>{if extension=="html"{(*ptr).status="HTML copy exported. Save DOCX to retain editing features.".into();InvalidateRect(hwnd,null(),0);return false;}clear_snapshot(&mut *ptr);(*ptr).path=Some(path.clone());(*ptr).protected=None;(*ptr).dirty=false;(*ptr).status="Saved".into();(*ptr).origin=None;if let Some((b,d))=written{(*ptr).origin=docx::preserve::Origin::new(b,d).ok();let s=&mut *ptr;if !s.save_note.is_empty(){s.status=format!("Saved. {}",s.save_note);}}send(edit,EM_SETMODIFY,0,0);record((*ptr).owner,&path);InvalidateRect(hwnd,null(),0);true},
        Err(e)=>{(*ptr).status=format!("Save failed: {e}");InvalidateRect(hwnd,null(),0);false}
    }
}}
unsafe fn can_leave(hwnd:HWND,p:*mut State)->bool{unsafe{hf::leave(hwnd,p);things::end_text(hwnd,&mut *p,true);if !sheets::settle(hwnd,p)||!pdfs::settle(hwnd,p){return false;}if !(*p).dirty{clear_snapshot(&mut *p);return true;}let r=MessageBoxW(hwnd,wide("Save changes before leaving this document?").as_ptr(),wide("Unsaved changes").as_ptr(),MB_YESNOCANCEL|MB_ICONQUESTION);if r==IDYES{save(hwnd,p,false)}else{if r==IDNO{clear_snapshot(&mut *p);}r==IDNO}}}
#[repr(C,packed(4))]struct FindRange{range:Range,text:*const u16,result:Range}
unsafe fn query(h:HWND)->Vec<u16>{unsafe{let mut b=vec![0u16;256];let n=GetWindowTextW(h,b.as_mut_ptr(),256).max(0) as usize;b.truncate(n);b.push(0);b}}
unsafe fn find_range(edit:HWND,q:&[u16],start:i32,end:i32,flags:u32)->Option<Range>{unsafe{let mut f=FindRange{range:Range{min:start,max:end},text:q.as_ptr(),result:Range{min:-1,max:-1}};if send(edit,WM_USER+124,(1|flags) as usize,&mut f as *mut _ as isize)<0{None}else{Some(f.result)}}}
unsafe fn search_action(s:&mut State,cmd:Cmd){unsafe{
    let q=query(s.find);if q.len()<=1{s.status="Enter text to find.".into();return;}let repl=query(s.replace);let edit=s.edit;let fl=s.find_flags;
    if cmd==Cmd::ReplaceAll{let mut pos=0;let mut count=0;while count<20000{let Some(r)=find_range(edit,&q,pos,-1,fl)else{break;};select_range(edit,r.min,r.max);send(edit,0xc2,1,repl.as_ptr() as isize);pos=selection(edit).max;count+=1;}s.status=format!("Replaced {count} matches{}",if count==20000{" (limit reached)"}else{""});return;}
    let sel=selection(edit);let matched=if cmd==Cmd::ReplaceOne&&sel.max>sel.min{find_range(edit,&q,sel.min,sel.max,fl).filter(|r|r.min==sel.min&&r.max==sel.max)}else{None};
    if let Some(r)=matched.or_else(||find_range(edit,&q,sel.max,-1,fl)).or_else(||find_range(edit,&q,0,sel.max,fl)){
        select_range(edit,r.min,r.max);if cmd==Cmd::ReplaceOne{send(edit,0xc2,1,repl.as_ptr() as isize);s.status="Replaced one match.".into();}else{s.status="Match selected.".into();send(edit,0xb7,0,0);}
    }else{s.status="No matches found.".into();}
}}
unsafe fn paginate(edit:HWND,dc:HDC,p:PageSetup)->Vec<Range>{unsafe{{let _=dc;pages::flow(edit,p).unwrap_or_default()}}}
fn parts_geometry(mut p:PageSetup,parts:&PageParts)->PageSetup{if p.border{p.left=p.left.max(360);p.right=p.right.max(360);p.top=p.top.max(360);p.bottom=p.bottom.max(360);}if parts.has_header(){p.top=p.top.max(720);}if parts.has_footer(){p.bottom=p.bottom.max(720);}p}
unsafe fn draw_watermark(dc:HDC,screen:HDC,setup:PageSetup,words:&str){unsafe{
 if words.is_empty(){return;}let dx=GetDeviceCaps(screen,LOGPIXELSX as i32).max(1);let dy=GetDeviceCaps(screen,LOGPIXELSY as i32).max(1);let size=(setup.width/20/words.chars().count().max(1) as i32).clamp(22,56);
 let font=CreateFontW(-(size*dy/72).max(1),0,450,450,600,0,0,0,1,0,0,4,0,wide("Calibri").as_ptr());if font.is_null(){return;}
 let old=SelectObject(dc,font);let bk=SetBkMode(dc,TRANSPARENT as i32);let color=SetTextColor(dc,rgb(0xe4e4e4));let align=SetTextAlign(dc,TA_CENTER|TA_BASELINE);let text=wide(words);TextOutW(dc,setup.width*dx/2880,setup.height*dy/2880,text.as_ptr(),(text.len()-1)as i32);SetTextAlign(dc,align);SetTextColor(dc,color);SetBkMode(dc,bk);SelectObject(dc,old);DeleteObject(font);
}}
/// Lines around a page.
unsafe fn draw_border(dc:HDC,screen:HDC,setup:PageSetup){unsafe{
 let dx=GetDeviceCaps(screen,LOGPIXELSX as i32).max(1);let dy=GetDeviceCaps(screen,LOGPIXELSY as i32).max(1);
 if setup.border{let pen=CreatePen(PS_SOLID,1,rgb(0x30343a));if !pen.is_null(){let old_pen=SelectObject(dc,pen);let old_brush=SelectObject(dc,GetStockObject(NULL_BRUSH));Rectangle(dc,180*dx/1440,180*dy/1440,(setup.width-180)*dx/1440,(setup.height-180)*dy/1440);SelectObject(dc,old_brush);SelectObject(dc,old_pen);DeleteObject(pen);}}
}}
unsafe fn render_preview(c:&Canvas,s:&mut State,w:i32,h:i32,top:i32,bg:u32){unsafe{
    let p=s.setup;let screen=GetDC(null_mut());if screen.is_null(){return;}
    if s.pages.is_empty(){ensure_pages(s);}
    if s.pages.is_empty(){ReleaseDC(null_mut(),screen);return;}s.page=s.page.min(s.pages.len()-1);
    let (pw,ph,_)=preview_geometry(s,w,h);let all=(paper_x(s,w,pw),pw,largest(s).0.max(1));let _=p;let viewport=(h-top-42).max(40);let count=s.pages.len();
    let offset=(crate::flow_layout::scroll_for_page(s.page,ph)+s.preview_scroll).clamp(0,crate::flow_layout::scroll_max(count,ph,viewport));
    let saved=SaveDC(c.dc);if saved==0{ReleaseDC(null_mut(),screen);return;}IntersectClipRect(c.dc,c.s(outline_width(s)),c.s(top),c.s(w),c.s(h-34));
    for i in crate::flow_layout::visible_pages(count,ph,viewport,offset){
    let y=top+4+crate::flow_layout::scroll_for_page(i,ph)-offset;let p=paper_of(s,i);let (pw,ph)=(all.1*p.width/all.2,all.1*p.height/all.2);let x=all.0+(all.1-pw)/2;let bw=p.width*GetDeviceCaps(screen,LOGPIXELSX as i32)/1440;let bh=p.height*GetDeviceCaps(screen,LOGPIXELSY as i32)/1440;
    c.outline(x-1,y-1,pw+2,ph+2,0,theme(s.dark).edge);let _=bg;c.box_fill(x,y,pw,ph,WHITE,0);
    let mem=CreateCompatibleDC(screen);let bmp=CreateCompatibleBitmap(screen,bw,bh);if !mem.is_null()&&!bmp.is_null(){let old=SelectObject(mem,bmp);PatBlt(mem,0,0,bw,bh,WHITENESS);pages::sheet_on(mem,s.edit,&s.parts,i,0.0,0.0,bw as f32/p.width as f32,&Default::default());SetStretchBltMode(c.dc,HALFTONE);StretchBlt(c.dc,c.s(x),c.s(y),c.s(pw),c.s(ph),mem,0,0,bw,bh,SRCCOPY);SelectObject(mem,old);}if !bmp.is_null(){DeleteObject(bmp);}if !mem.is_null(){DeleteDC(mem);}}RestoreDC(c.dc,saved);ReleaseDC(null_mut(),screen);
}}
fn recovery_dir()->io::Result<PathBuf>{
    let base=std::env::var_os("LOCALAPPDATA").ok_or_else(||io::Error::other("LOCALAPPDATA unavailable"))?;
    let dir=PathBuf::from(base).join("RustOfficeSuite").join("Recovery");fs::create_dir_all(&dir)?;std::result::Result::Ok(dir)
}
fn recovery_path(dir:&Path)->PathBuf{
    static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
    let time=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
    dir.join(format!("Recovery-{}-{time}-{}.docx",std::process::id(),NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)))
}
fn clear_snapshot(s:&mut State){if let Some(path)=s.recovery.take(){let _=fs::remove_file(path);}}
unsafe fn snapshot(s:&mut State,dir:&Path)->io::Result<()>{unsafe{
    if !s.dirty||s.loading||s.encrypted{return std::result::Result::Ok(());}
    let deck=s.deck.is_some();let book=s.book.as_ref().map(|d|if d.kind=="xlsm"{"xlsm"}else{"xlsx"});let pdf=s.pdf.is_some();if pdf&&pdfs::busy(s){return std::result::Result::Ok(());}let bytes=if deck{slides::output(s)?}else if pdf{pdfs::output(s)?}else if let Some(k)=book{sheets::output(s,k)?}else{docx_output(s)?.0};
    let path=s.recovery.clone().unwrap_or_else(||recovery_path(dir).with_extension(if deck{"pptx"}else if pdf{"pdf"}else{book.unwrap_or("docx")}));
    docx::atomic_write(&path,&bytes)?;s.recovery=Some(path);std::result::Result::Ok(())
}}
unsafe fn specific_dialog(hwnd:HWND,pdf:bool,initial_dir:Option<&Path>)->Option<PathBuf>{unsafe{
    let mut buf=vec![0u16;32768];let name=wide("Document.pdf");if pdf{buf[..name.len()].copy_from_slice(&name);}
    let filter:Vec<u16>=if pdf{"PDF document (*.pdf)\0*.pdf\0\0"}else{"Recovery copy (*.docx;*.pptx;*.xlsx;*.xlsm;*.pdf)\0*.docx;*.pptx;*.xlsx;*.xlsm;*.pdf\0\0"}.encode_utf16().collect();
    let default=wide(if pdf{"pdf"}else{"docx"});
    use std::os::windows::ffi::{OsStrExt,OsStringExt};
    let folder=initial_dir.map(|p|p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>());
    let mut o:OPENFILENAMEW=std::mem::zeroed();o.lStructSize=std::mem::size_of::<OPENFILENAMEW>() as u32;o.hwndOwner=hwnd;o.lpstrFilter=filter.as_ptr();o.nFilterIndex=1;o.lpstrFile=buf.as_mut_ptr();o.nMaxFile=buf.len() as u32;o.lpstrDefExt=default.as_ptr();o.lpstrInitialDir=folder.as_ref().map(|f|f.as_ptr()).unwrap_or(null());o.Flags=OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER|if pdf{OFN_OVERWRITEPROMPT}else{OFN_FILEMUSTEXIST};
    if (if pdf{GetSaveFileNameW(&mut o)}else{GetOpenFileNameW(&mut o)})==0{return None;}
    Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..buf.iter().position(|x|*x==0).unwrap_or(buf.len())])))
}}
fn bitmap_info(width:i32,height:i32)->BITMAPINFO{let mut bi:BITMAPINFO=unsafe{std::mem::zeroed()};bi.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;bi.bmiHeader.biWidth=width;bi.bmiHeader.biHeight=-height;bi.bmiHeader.biPlanes=1;bi.bmiHeader.biBitCount=32;bi.bmiHeader.biCompression=BI_RGB;bi}
unsafe fn rendered_page(edit:HWND,screen:HDC,setup:PageSetup,frames:&[Range],parts:&PageParts,page:usize,total:usize)->io::Result<crate::pdf_export::PageImage>{unsafe{
    let setup=crate::text_control::core(edit).and_then(|c|{c.layout();c.pages.pages.get(page-1)}).map_or(setup,|p|p.setup);let bw=setup.width*GetDeviceCaps(screen,LOGPIXELSX as i32)/1440;let bh=setup.height*GetDeviceCaps(screen,LOGPIXELSY as i32)/1440;
    if bw<=0||bh<=0||bw as i64*bh as i64>20_000_000{return Err(io::Error::other("Page exceeds raster export limit"));}
    let bi=bitmap_info(bw,bh);let mut pixels:*mut c_void=null_mut();let dc=CreateCompatibleDC(screen);
    if dc.is_null(){return Err(io::Error::other("Cannot create page rendering context"));}
    let bmp=CreateDIBSection(dc,&bi,DIB_RGB_COLORS,&mut pixels,null_mut(),0);if bmp.is_null()||pixels.is_null(){DeleteDC(dc);return Err(io::Error::other("Cannot allocate page bitmap"));}
    let old=SelectObject(dc,bmp);PatBlt(dc,0,0,bw,bh,WHITENESS);let _=(frames,total);let drawn=if pages::sheet_on(dc,edit,parts,page-1,0.0,0.0,bw as f32/setup.width as f32,&Default::default()){std::result::Result::Ok(())}else{Err(io::Error::other("Page not found"))};GdiFlush();
    let bytes=std::slice::from_raw_parts(pixels as *const u8,(bw*bh*4) as usize).to_vec();
    SelectObject(dc,old);DeleteObject(bmp);DeleteDC(dc);
    drawn?;
    std::result::Result::Ok(crate::pdf_export::PageImage{width:bw as u32,height:bh as u32,bgra:bytes})
}}
/// Colours of the document window.
struct Theme{chrome:u32,ribbon:u32,canvas:u32,ink:u32,muted:u32,line:u32,edge:u32,accent:u32,hover:u32,hover_chrome:u32,on:u32}
fn theme(dark:bool)->Theme{if dark{Theme{chrome:0x17181a,ribbon:0x242528,canvas:0x101113,ink:0xe9e9eb,muted:0x9d9ea6,line:0x393a3f,edge:0x000000,accent:0x86b4f7,hover:0x323338,hover_chrome:0x2b2c30,on:0x33435b}}
    else{Theme{chrome:0xe4e5e9,ribbon:0xfcfcfd,canvas:0xeeeff2,ink:0x1c1d21,muted:0x63656e,line:0xdcdde2,edge:0xc8cad1,accent:0x1f5fbf,hover:0xeeeff3,hover_chrome:0xd5d7dd,on:0xdde8f8}}}
/// Height of the status bar.
const STATUS:i32=26;
const MIN_WIDTH:i32=860;
/// The page as recorded drawing, so it can be painted at any resolution. It is recorded in twips.
unsafe fn recorded_page(edit:HWND,screen:HDC,setup:PageSetup,_:&[Range],parts:&PageParts,page:usize,total:usize)->io::Result<crate::pdf_text::Recording>{unsafe{
    let c=crate::text_control::core(edit).ok_or_else(||io::Error::other("No pages"))?;c.set_parts(parts);c.layout();let p=c.pages.pages.get(page-1).ok_or_else(||io::Error::other("Page not found"))?;let _=setup;let setup=p.setup;
    crate::pdf_text::Recording::new(screen,setup.width,setup.height,|dc|{
        draw_watermark(dc,screen,setup,crate::text_heads::mark(&c.parts,p));let keep=SaveDC(dc);SetMapMode(dc,MM_ANISOTROPIC);SetWindowExtEx(dc,1440,1440,null_mut());SetViewportExtEx(dc,GetDeviceCaps(screen,LOGPIXELSX as i32),GetDeviceCaps(screen,LOGPIXELSY as i32),null_mut());
        crate::text_control::with_shaper(|f|crate::text_paint::page(dc,&c.s,f,p,0.0,0.0,1.0,&crate::text_paint::Look{fine:true,number:Some(page),..Default::default()}));crate::text_heads::draw(dc,&c.parts,p,total,0.0,0.0,1.0,&crate::text_paint::Look{fine:true,..Default::default()},None);RestoreDC(dc,keep);draw_border(dc,screen,setup);let _=total;std::result::Result::Ok(())
    })
}}
/// Pixel size of a page at roughly the requested resolution, within limits.
fn page_pixels(setup:PageSetup,dpi:f64)->(i32,i32){let (w,h)=(setup.width as f64/1440.0,setup.height as f64/1440.0);let dpi=dpi.min((20_000_000.0/(w*h)).sqrt());((w*dpi) as i32,(h*dpi) as i32)}
unsafe fn complete_pages(edit:HWND,dc:HDC,setup:PageSetup)->io::Result<Vec<Range>>{unsafe{
    let len=raw_units(edit)?.len() as i32;let pages=paginate(edit,dc,setup);
    if pages.is_empty()||pages.len()>200||pages.last().unwrap().max!=len{return Err(io::Error::other("Export needs complete pagination and supports at most 200 pages."));}
    std::result::Result::Ok(pages)
}}
/// The paper of every page.
unsafe fn papers(edit:HWND,setup:PageSetup,n:usize)->Vec<PageSetup>{unsafe{let c=crate::text_control::core(edit);(0..n).map(|i|c.as_ref().and_then(|c|c.pages.pages.get(i)).map_or(setup,|p|p.setup)).collect()}}
/// A page turned by a quarter, for paper that lies the other way in the printer.
fn quarter(i:crate::pdf_export::PageImage)->crate::pdf_export::PageImage{let (w,h)=(i.width as usize,i.height as usize);let mut b=vec![0u8;i.bgra.len()];for y in 0..h{for x in 0..w{let (from,to)=((y*w+x)*4,((w-1-x)*h+y)*4);b[to..to+4].copy_from_slice(&i.bgra[from..from+4]);}}crate::pdf_export::PageImage{width:h as u32,height:w as u32,bgra:b}}
unsafe fn export_pdf(edit:HWND,setup:PageSetup,parts:&PageParts,path:&Path)->io::Result<()>{unsafe{
    let dc=GetDC(null_mut());if dc.is_null(){return Err(io::Error::other("Cannot obtain screen context"));}
    let result=(||{let pages=complete_pages(edit,dc,setup)?;
        let mut pdf=crate::pdf_export::Pdf::new(pages.len(),setup.width,setup.height)?;
        let raw=raw_units(edit)?;let mut fonts=crate::pdf_text::Fonts::default();let papers=papers(edit,setup,pages.len());
        let heads=crate::text_heads::words(&docx::preserve::heads::enriched(parts));let total=pages.len();for (i,page) in pages.chunks(1).enumerate(){
            let text=format!("{}{}{}",String::from_utf16_lossy(&raw[page[0].min as usize..page[page.len()-1].max as usize]),heads,parts.footer_label(i+1,total));
            let (w,h)=page_pixels(papers[i],200.0);pdf.paper(papers[i].width,papers[i].height);let (image,spans)=recorded_page(edit,dc,setup,page,parts,i+1,total)?.split(dc,w,h,&text,&mut fonts)?;pdf.text_page(&image,&spans,&fonts.list)?;
        }
        // Headings become bookmarks.
        let marks:Vec<_>=outline_entries(edit).unwrap_or_default().into_iter().map(|h|(h.level,h.text,pages.iter().position(|r|h.start<r.max).unwrap_or(pages.len()-1))).collect();pdf.outline(&marks);
        docx::atomic_write(path,&pdf.finish_with(&fonts.list)?)
    })();ReleaseDC(null_mut(),dc);result
}}
unsafe fn print_document(hwnd:HWND,edit:HWND,setup:PageSetup,parts:&PageParts)->io::Result<bool>{unsafe{
    use windows_sys::Win32::Storage::Xps::{StartDocW,StartPage,EndPage,EndDoc,AbortDoc,DOCINFOW};
    let screen=GetDC(null_mut());if screen.is_null(){return Err(io::Error::other("Cannot obtain screen context"));}
    let result=(||{
        let pages=complete_pages(edit,screen,setup)?;
        let mut pd:PRINTDLGW=std::mem::zeroed();pd.lStructSize=std::mem::size_of::<PRINTDLGW>() as u32;pd.hwndOwner=hwnd;
        pd.Flags=PD_RETURNDC|PD_NOSELECTION|PD_NOPAGENUMS|PD_USEDEVMODECOPIESANDCOLLATE;pd.nCopies=1;pd.nMinPage=1;pd.nMaxPage=pages.len() as u16;
        let accepted=PrintDlgW(&mut pd)!=0;let printer=pd.hDC;let dm=pd.hDevMode;let dn=pd.hDevNames;
        if !dm.is_null(){GlobalFree(dm);}if !dn.is_null(){GlobalFree(dn);}
        if !accepted{if !printer.is_null(){DeleteDC(printer);}return std::result::Result::Ok(false);}
        if printer.is_null(){return Err(io::Error::other("No printer context"));}
        let res=(||{
            let name=wide("Rust Office document");let info=DOCINFOW{cbSize:std::mem::size_of::<DOCINFOW>() as i32,lpszDocName:name.as_ptr(),..std::mem::zeroed()};
            if StartDocW(printer,&info)<=0{return Err(io::Error::other("Printer job could not start"));}
            let job=(||{
                let area_w=GetDeviceCaps(printer,HORZRES as i32);let area_h=GetDeviceCaps(printer,VERTRES as i32);
                let dpi_x=GetDeviceCaps(printer,LOGPIXELSX as i32);let dpi_y=GetDeviceCaps(printer,LOGPIXELSY as i32);
                if area_w<=0||area_h<=0||dpi_x<=0||dpi_y<=0{return Err(io::Error::other("Invalid printer printable area"));}
                let papers=papers(edit,setup,pages.len());
                let heads=crate::text_heads::words(&docx::preserve::heads::enriched(parts));let total=pages.len();for (i,page) in pages.chunks(1).enumerate(){let q=papers[i];let (pw,ph)=page_pixels(q,300.0);let mut img=recorded_page(edit,screen,setup,page,parts,i+1,total)?.image(screen,pw,ph)?;
                    let turn=q.width!=q.height&&(q.width>q.height)!=(area_w>area_h);let (qw,qh)=if turn{img=quarter(img);(q.height,q.width)}else{(q.width,q.height)};
                    let page_w=qw as f64*dpi_x as f64/1440.0;let page_h=qh as f64*dpi_y as f64/1440.0;let scale=(area_w as f64/page_w).min(area_h as f64/page_h).min(1.0);let w=(page_w*scale) as i32;let h=(page_h*scale) as i32;if StartPage(printer)<=0{return Err(io::Error::other("Printer page could not start"));}
                    let bi=bitmap_info(img.width as i32,img.height as i32);SetStretchBltMode(printer,HALFTONE);
                    let r=StretchDIBits(printer,(area_w-w)/2,(area_h-h)/2,w,h,0,0,img.width as i32,img.height as i32,img.bgra.as_ptr() as *const c_void,&bi,DIB_RGB_COLORS,SRCCOPY);
                    if r<=0||EndPage(printer)<=0{return Err(io::Error::other("Printer page failed"));}
                }if EndDoc(printer)<=0{return Err(io::Error::other("Printer job failed"));}std::result::Result::Ok(true)
            })();if job.is_err(){AbortDoc(printer);}job
        })();DeleteDC(printer);res
    })();ReleaseDC(null_mut(),screen);result
}}

/// Print recorded pages: `each` gives a page and its paper in twips.
unsafe fn print_pages(hwnd:HWND,title:&str,total:usize,each:&mut dyn FnMut(HDC,usize)->io::Result<(crate::pdf_text::Recording,i32,i32)>)->io::Result<bool>{unsafe{
    use windows_sys::Win32::Storage::Xps::{StartDocW,StartPage,EndPage,EndDoc,AbortDoc,DOCINFOW};
    let screen=GetDC(null_mut());if screen.is_null(){return Err(io::Error::other("Cannot obtain screen context"));}
    let result=(||{
        let mut pd:PRINTDLGW=std::mem::zeroed();pd.lStructSize=std::mem::size_of::<PRINTDLGW>() as u32;pd.hwndOwner=hwnd;
        pd.Flags=PD_RETURNDC|PD_NOSELECTION|PD_USEDEVMODECOPIESANDCOLLATE;pd.nCopies=1;pd.nMinPage=1;pd.nMaxPage=total.clamp(1,65535) as u16;pd.nFromPage=1;pd.nToPage=pd.nMaxPage;
        let accepted=PrintDlgW(&mut pd)!=0;let printer=pd.hDC;let dm=pd.hDevMode;let dn=pd.hDevNames;
        if !dm.is_null(){GlobalFree(dm);}if !dn.is_null(){GlobalFree(dn);}
        if !accepted{if !printer.is_null(){DeleteDC(printer);}return std::result::Result::Ok(false);}
        if printer.is_null(){return Err(io::Error::other("No printer context"));}
        let list=if pd.Flags&PD_PAGENUMS!=0{(pd.nFromPage.max(1) as usize-1)..(pd.nToPage as usize).min(total)}else{0..total};
        let res=(||{
            let name=wide(title);let info=DOCINFOW{cbSize:std::mem::size_of::<DOCINFOW>() as i32,lpszDocName:name.as_ptr(),..std::mem::zeroed()};
            if StartDocW(printer,&info)<=0{return Err(io::Error::other("Printer job could not start"));}
            let job=(||{
                let (area_w,area_h)=(GetDeviceCaps(printer,HORZRES as i32),GetDeviceCaps(printer,VERTRES as i32));let (dpi_x,dpi_y)=(GetDeviceCaps(printer,LOGPIXELSX as i32),GetDeviceCaps(printer,LOGPIXELSY as i32));
                if area_w<=0||area_h<=0||dpi_x<=0||dpi_y<=0{return Err(io::Error::other("Invalid printer printable area"));}
                for i in list{let (page,pw,ph)=each(screen,i)?;let k=300.0/1440.0;let mut img=page.image(screen,(pw as f64*k) as i32,(ph as f64*k) as i32)?;
                    let turn=pw!=ph&&(pw>ph)!=(area_w>area_h);let (qw,qh)=if turn{img=quarter(img);(ph,pw)}else{(pw,ph)};
                    let page_w=qw as f64*dpi_x as f64/1440.0;let page_h=qh as f64*dpi_y as f64/1440.0;let scale=(area_w as f64/page_w).min(area_h as f64/page_h).min(1.0);let (w,h)=((page_w*scale) as i32,(page_h*scale) as i32);if StartPage(printer)<=0{return Err(io::Error::other("Printer page could not start"));}
                    let bi=bitmap_info(img.width as i32,img.height as i32);SetStretchBltMode(printer,HALFTONE);
                    let r=StretchDIBits(printer,(area_w-w)/2,(area_h-h)/2,w,h,0,0,img.width as i32,img.height as i32,img.bgra.as_ptr() as *const c_void,&bi,DIB_RGB_COLORS,SRCCOPY);
                    if r<=0||EndPage(printer)<=0{return Err(io::Error::other("Printer page failed"));}
                }if EndDoc(printer)<=0{return Err(io::Error::other("Printer job failed"));}std::result::Result::Ok(true)
            })();if job.is_err(){AbortDoc(printer);}job
        })();DeleteDC(printer);res
    })();ReleaseDC(null_mut(),screen);result
}}

fn ribbon_bottom(s:&State)->i32{ribbon::BOTTOM+if s.parts_panel{57}else if s.search||s.link_panel{51}else{0}+if s.narrow&&(s.parts_panel||s.search||s.link_panel){38}else{0}}
#[cfg(test)]const PANEL_SHIFT:i32=ribbon::BOTTOM-154;
fn content_top(s:&State)->i32{ribbon_bottom(s)+if s.ruler{24}else{1}}
fn outline_width(s:&State)->i32{if s.deck.is_some(){slides::list_width(s)}else if s.outline||s.style_panel{250}else{0}}
/// Paper of the section that holds the cursor.
fn here(s:&State)->PageSetup{unsafe{crate::text_control::core(s.edit).map_or(s.setup,|c|{let n=c.part_at(c.active);if n+1<c.sections.len(){c.sections[n].setup}else{s.setup}})}}
/// Give the section at the cursor another paper; says so when there are more sections.
unsafe fn set_here(s:&mut State,q:PageSetup)->&'static str{unsafe{
    let mut many=false;s.dirty=true;match crate::text_control::core(s.edit).map(|c|{let n=c.part_at(c.active);many=c.sections.len()>1;(c,n)}){Some((c,n)) if n+1<c.sections.len()=>{c.set_part(n,|_|q);crate::text_control::report(s.edit);},_=>s.setup=q}
    s.pages.clear();ensure_pages(s);if many{"Applied to this section only."}else{""}
}}
/// Paper of one page, counted from 0.
fn paper_of(s:&State,page:usize)->PageSetup{unsafe{crate::text_control::core(s.edit).and_then(|c|c.pages.pages.get(page)).map_or(s.setup,|p|p.setup)}}
/// The widest and the highest paper of the document.
fn largest(s:&State)->(i32,i32){unsafe{crate::text_control::core(s.edit)}.filter(|c|!c.pages.pages.is_empty()).map_or((s.setup.width,s.setup.height),|c|c.pages.pages.iter().fold((0,0),|m,p|(m.0.max(p.setup.width),m.1.max(p.setup.height))))}
fn paper_base(s:&State)->i32{(largest(s).0/15).max(1)}
fn edit_ratio(s:&State,w:i32)->(i32,i32){let base=paper_base(s);let across=if s.view.across{2}else{1};let limit=(((w-outline_width(s)-68).max(200)-16*(across-1))/across*100/base).max(10);let pct=if s.zoom==0{limit.min(200)}else{s.zoom.min(limit).max(10)};let mut a=pct;let mut b=100;while b!=0{let rem=a%b;a=b;b=rem;}let n=pct/a;let d=100/a;if n<=64&&d<=64{(n,d)}else{((pct*32/100).max(1),32)}}
fn paper_width(s:&State,w:i32)->i32{let(n,d)=edit_ratio(s,w);(paper_base(s)*n/d).max(1)}
fn preview_geometry(s:&State,w:i32,h:i32)->(i32,i32,i32){let base=paper_base(s);let (wide,high)=largest(s);let bh=(high/15).max(1);let available=(w-outline_width(s)-68).max(200);let view=(h-content_top(s)-42).max(40);let pct=if s.preview_zoom==0{(available*100/base).min(view*100/bh).min(200)}else{s.preview_zoom.min(available*100/base)}.max(5);let pw=(base*pct/100).max(1);let ph=pw*high/wide;(pw,ph,pct)}
fn displayed_zoom(s:&State,w:i32,h:i32)->i32{if s.deck.is_some(){slides::zoom(s)}else if let Some(d)=&s.book{d.zoom() as i32}else if s.pdf.is_some(){pdfs::zoom(s)}else if s.preview{preview_geometry(s,w,h).2}else{let(n,d)=edit_ratio(s,w);(n*100+d/2)/d}}
unsafe fn set_native_zoom(edit:HWND,n:i32,d:i32){unsafe{let(mut a,mut b)=(0u32,0u32);send(edit,WM_USER+224,&mut a as *mut _ as usize,&mut b as *mut _ as isize);if a*d as u32!=b*n as u32||b==0{send(edit,WM_USER+225,n as usize,d as isize);}}}
fn paper_x(s:&State,w:i32,pw:i32)->i32{outline_width(s)+(w-outline_width(s)-pw)/2}
const CUES:[&str;3]=["Search files by name or folder","Filter headings","Search templates"];
/// Hint text inside an empty box. The built-in one needs a themed-controls manifest, which this program does not carry.
unsafe extern "system" fn cue_proc(e:HWND,msg:u32,wp:WPARAM,lp:LPARAM,_:usize,which:usize)->LRESULT{unsafe{
    let r=DefSubclassProc(e,msg,wp,lp);
    match msg{
        WM_CHAR|WM_KEYDOWN|WM_SETTEXT|WM_PASTE|WM_CUT|WM_UNDO|WM_SETFOCUS|WM_KILLFOCUS if GetWindowTextLengthW(e)<2=>{InvalidateRect(e,null(),1);}
        WM_PAINT if GetWindowTextLengthW(e)==0=>{let p=GetWindowLongPtrW(GetParent(e),GWLP_USERDATA) as *const State;if !p.is_null(){
            let dc=GetDC(e);let old=SelectObject(dc,send(e,WM_GETFONT,0,0) as HGDIOBJ);SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,rgb(theme((*p).dark).muted));let mut r:RECT=std::mem::zeroed();send(e,0xb2,0,&mut r as *mut _ as isize);
            let t=wide(CUES[which.min(2)]);DrawTextW(dc,t.as_ptr(),-1,&mut r,DT_LEFT|DT_SINGLELINE|DT_NOPREFIX|DT_END_ELLIPSIS);SelectObject(dc,old);ReleaseDC(e,dc);}}
        _=>{}
    }r
}}
unsafe fn layout(hwnd:HWND,s:&mut State){unsafe{let (w,h,dpi)=logical_size(hwnd);s.narrow=w<MIN_WIDTH;if s.deck.is_some(){slides::layout(hwnd,s);}let top=content_top(s);if s.book.is_some(){sheets::layout(hwnd,s);}else if s.pdf.is_some(){pdfs::layout(hwnd,s);}else{pages::place(hwnd,s);}let second=|i:usize,step:i32|if s.narrow{(0,i as i32*38)}else{(i as i32*step,0)};
    for (i,e) in [s.find,s.replace].into_iter().enumerate(){if !e.is_null(){ShowWindow(e,if (s.search||s.link_panel)&&!s.gallery&&!s.file_menu.open{SW_SHOW}else{SW_HIDE});let o=second(i,300);MoveWindow(e,(90+o.0)*dpi/96,(ribbon::BOTTOM+14+o.1)*dpi/96,188*dpi/96,19*dpi/96,1);}}for (i,e) in [s.header_input,s.footer_input].into_iter().enumerate(){if !e.is_null(){ShowWindow(e,if s.parts_panel&&!s.gallery&&!s.file_menu.open{SW_SHOW}else{SW_HIDE});let o=second(i,310);MoveWindow(e,(88+o.0)*dpi/96,(ribbon::BOTTOM+14+o.1)*dpi/96,214*dpi/96,19*dpi/96,1);}}if !s.outline_filter.is_null(){ShowWindow(s.outline_filter,if s.outline&&!s.gallery&&!s.file_menu.open{SW_SHOW}else{SW_HIDE});MoveWindow(s.outline_filter,24*dpi/96,(top+51)*dpi/96,202*dpi/96,19*dpi/96,1);}if !s.template_search.is_null(){ShowWindow(s.template_search,if s.gallery&&!s.file_menu.open{SW_SHOW}else{SW_HIDE});MoveWindow(s.template_search,(w-300)*dpi/96,83*dpi/96,262*dpi/96,19*dpi/96,1);}file_menu::place(hwnd,s,w,h,dpi);}}
fn button(c:&Canvas,s:&mut State,x:i32,y:i32,w:i32,h:i32,t:&str,cmd:Cmd,fill:u32,fg:u32,active:bool){let col=if active{theme(s.dark).on}else if s.hover==Some(cmd){blend(fill,fg,9)}else{fill};c.box_fill(x,y,w,h,col,4);c.text(x+3,y,w-6,h,t,12,fg,if active{600}else{400},DT_CENTER);s.hits.push((c.rect(x,y,w,h),cmd));}
fn draw_editor(c:&Canvas,s:&mut State,w:i32,h:i32){s.narrow=w<MIN_WIDTH;
    if !s.layout_pending&&s.pages.is_empty(){unsafe{ensure_pages(s);}}s.hits.clear();let t=theme(s.dark);let (ink,muted,soft)=(t.ink,t.muted,t.hover);
    c.box_fill(0,0,w,h,t.canvas,0);unsafe{tabs::draw(c,s,w,&t);}
    if s.file_menu.open{file_menu::draw(c,s,w,h);return;}
    if s.gallery{draw_template_gallery(c,s,w,h,t.canvas,t.ribbon,ink,muted,soft);return;}
    c.box_fill(0,tabs::STRIP,w,ribbon_bottom(s)-tabs::STRIP,t.ribbon,0);c.box_fill(0,ribbon_bottom(s)-1,w,1,t.line,0);ribbon::draw(c,s,w,&t);
    let y=ribbon::BOTTOM;let named=|c:&Canvas,x:i32,n:&str|c.text(x,y+9,60,28,n,12,muted,400,DT_LEFT);
    if s.narrow&&(s.parts_panel||s.link_panel||s.search){
        // Two rows, for one side of a split window.
        let (names,bw)=if s.parts_panel{(["Header","Footer"],230)}else if s.link_panel{(["Text","Address"],204)}else{(["Find","Replace"],204)};for (i,n) in names.into_iter().enumerate(){let yy=y+i as i32*38;c.text(18,yy+9,60,28,n,12,muted,400,DT_LEFT);c.outline(80,yy+8,bw,30,4,t.edge);}
        let f=s.find_flags;let main=if s.dark{0x101113}else{WHITE};let list:Vec<(i32,i32,i32,&str,Cmd,bool)>=if s.parts_panel{vec![(0,318,120,match s.draft_numbering{Numbering::None=>"No numbers",Numbering::Page=>"Page 1",Numbering::PageOfTotal=>"Page 1 of 3"},Cmd::PartsNumber,false),(1,318,28,"\u{2026}",Cmd::PartsAlign,false),(1,352,28,"\u{2713}",Cmd::PartsApply,true),(1,386,28,"\u{2715}",Cmd::PartsCancel,false)]}else if s.link_panel{vec![(0,292,64,"Insert",Cmd::LinkApply,true),(0,360,64,"Cancel",Cmd::LinkCancel,false),(1,292,84,"Open link",Cmd::LinkOpen,false)]}else{vec![(0,292,50,"Next",Cmd::FindNext,false),(0,346,34,"Aa",Cmd::FindCase,f&4!=0),(0,384,48,"Word",Cmd::FindWord,f&2!=0),(1,292,68,"Replace",Cmd::ReplaceOne,false),(1,364,36,"All",Cmd::ReplaceAll,false)]};
        for (row,x,w,n,cmd,on) in list{button(c,s,x,y+8+row*38,w,30,n,cmd,if on{t.accent}else{soft},if on{main}else{ink},false);}
    }else{
    let boxes:&[(i32,i32)]=if s.parts_panel{&[(80,230),(390,230)]}else if s.link_panel||s.search{&[(82,204),(382,204)]}else{&[]};for (x,w) in boxes{c.outline(*x,y+8,*w,30,4,t.edge);}
    if s.parts_panel{named(c,18,"Header");named(c,328,"Footer");button(c,s,630,y+8,130,30,match s.draft_numbering{Numbering::None=>"No numbers",Numbering::Page=>"Page 1",Numbering::PageOfTotal=>"Page 1 of 3"},Cmd::PartsNumber,soft,ink,false);button(c,s,766,y+8,24,30,"…",Cmd::PartsAlign,soft,ink,false);button(c,s,796,y+8,28,30,"✓",Cmd::PartsApply,t.accent,if s.dark{0x101113}else{WHITE},false);button(c,s,828,y+8,28,30,"✕",Cmd::PartsCancel,soft,ink,false);}
    else if s.link_panel{named(c,18,"Text");named(c,302,"Address");button(c,s,600,y+8,70,30,"Insert",Cmd::LinkApply,t.accent,if s.dark{0x101113}else{WHITE},false);button(c,s,676,y+8,84,30,"Open link",Cmd::LinkOpen,soft,ink,false);button(c,s,766,y+8,70,30,"Cancel",Cmd::LinkCancel,soft,ink,false);}
    else if s.search{named(c,18,"Find");named(c,302,"Replace");button(c,s,598,y+8,50,30,"Next",Cmd::FindNext,soft,ink,false);button(c,s,652,y+8,68,30,"Replace",Cmd::ReplaceOne,soft,ink,false);button(c,s,724,y+8,36,30,"All",Cmd::ReplaceAll,soft,ink,false);let f=s.find_flags;for (x,w,n,cmd,on) in [(768,34,"Aa",Cmd::FindCase,f&4!=0),(806,48,"Word",Cmd::FindWord,f&2!=0)]{button(c,s,x,y+8,w,30,n,cmd,if on{t.accent}else{soft},if on{if s.dark{0x101113}else{WHITE}}else{ink},false);}}}
    let top=content_top(s);if s.preview{unsafe{render_preview(c,s,w,h,top,t.canvas);}}else if !s.apart(){unsafe{pages::draw(c,s,w,h,&t);if s.deck.is_some(){slides::draw(c,s,h,&t);}}}
    if s.outline{draw_outline(c,s,top,h,t.ribbon,ink,muted,soft);}if s.style_panel{presets::draw(c,s,top,h,t.ribbon,ink,muted,soft);}rulers::draw(c,s,w,h,&t);
    let y=h-STATUS;c.box_fill(0,y,w,STATUS,t.ribbon,0);c.box_fill(0,y,w,1,t.line,0);
    let count=s.pages.len();let page=if s.preview{s.page}else{caret_page(s)}+1;let part=unsafe{crate::text_control::core(s.edit)}.filter(|c|c.sections.len()>1&&!s.preview).map_or(String::new(),|c|format!("     Section {}",c.part_at(c.active)+1));let deck=s.deck.is_some();let pdf=s.pdf.is_some();let book=s.apart();let (place,sums)=if pdf{pdfs::standing(s)}else if book{sheets::standing(s)}else{(format!("{} {page} of {}",if deck{"Slide"}else{"Page"},count.max(1)),String::new())};let label=if deck{place.clone()}else if book{format!("{place}     {sums}")}else{if let Some(i)=&s.inner{i.name()}else{format!("{place}     {} word{}{part}",s.words,if s.words==1{""}else{"s"})}};let lw=c.width(&label,12,400);let pw=c.width(&format!("{place}  "),12,400);if s.hover==Some(Cmd::GoTo){c.box_fill(8,y+3,pw+6,20,soft,4);}if !book&&s.hover==Some(Cmd::WordCount){c.box_fill(pw+18,y+3,lw-pw+4,20,soft,4);}c.text(14,y,lw+4,STATUS,&label,12,muted,400,DT_LEFT);s.hits.push((c.rect(8,y+3,pw+6,20),Cmd::GoTo));if !deck&&!book{s.hits.push((c.rect(pw+18,y+3,lw-pw+4,20),Cmd::WordCount));}
    let zx=w-142;ribbon::status_icon(c,s,&t,zx,y+3,Cmd::ZoomOut,false);if s.hover==Some(Cmd::ZoomMenu){c.box_fill(zx+28,y+3,54,20,soft,4);}c.text(zx+28,y,54,STATUS,&format!("{}%",displayed_zoom(s,w,h)),12,ink,400,DT_CENTER);s.hits.push((c.rect(zx+28,y+3,54,20),Cmd::ZoomMenu));ribbon::status_icon(c,s,&t,zx+84,y+3,Cmd::ZoomIn,false);
    let across=if pdf{pdfs::active(s,pdfs::Pf::Whole)}else if book{sheets::active(s,sheets::Sh::Preview)}else{s.view.across};ribbon::status_icon(c,s,&t,zx-38,y+3,if deck{Cmd::Sl(slides::Sl::ShowHere)}else if pdf{Cmd::Pd(pdfs::Pf::Whole)}else if book{Cmd::Sh(sheets::Sh::Preview)}else{Cmd::Across},across);ribbon::status_icon(c,s,&t,zx-72,y+3,Cmd::NextPage,false);ribbon::status_icon(c,s,&t,zx-100,y+3,Cmd::PrevPage,false);
    let hint=s.hover.map(ribbon::hint).unwrap_or("");let text=if hint.is_empty(){s.status.as_str()}else{hint};let x=lw+34;if zx-112>x+20{c.text(x,y,zx-112-x,STATUS,text,12,muted,400,DT_LEFT);}
}
fn draw_outline(c:&Canvas,s:&mut State,top:i32,h:i32,toolbar:u32,ink:u32,muted:u32,action_bg:u32){
 if s.outline_dirty&&s.inner.is_none(){s.outline_entries=unsafe{outline_entries(s.edit)}.unwrap_or_default();s.outline_dirty=false;}
 c.box_fill(0,top,250,(h-top-30).max(1),toolbar,0);
 c.label(16,top+8,218,32,"Document outline",17,ink,true,false);
 c.outline(16,top+46,218,28,4,theme(s.dark).edge);button(c,s,16,top+82,218,32,"Insert contents",Cmd::Contents,action_bg,ink,false);
 let query=unsafe{let mut b=[0u16;256];let n=GetWindowTextW(s.outline_filter,b.as_mut_ptr(),256).max(0) as usize;String::from_utf16_lossy(&b[..n]).trim().to_lowercase()};let matched=s.outline_entries.iter().enumerate().filter(|(_,e)|e.text.to_lowercase().contains(&query)).map(|(i,_)|i).collect::<Vec<_>>();let rows=((h-top-200)/32).max(1) as usize;let pages=matched.len().div_ceil(rows).max(1);s.outline_page=s.outline_page.min(pages-1);
 if matched.is_empty(){c.label(16,top+126,218,38,if s.outline_entries.is_empty(){"Apply Heading styles"}else{"No matching headings"},13,muted,false,false);}
 let subset=matched.iter().skip(s.outline_page*rows).take(rows).map(|&i|{let e=&s.outline_entries[i];(i,e.level,e.text.clone())}).collect::<Vec<_>>();
 for (row,(i,level,text)) in subset.into_iter().enumerate(){let x=16+(level-1).min(5) as i32*10;let y=top+124+row as i32*32;let cmd=Cmd::OutlineJump(i);if s.hover==Some(cmd){c.box_fill(9,y,232,30,action_bg,5);}c.label(x,y,232-x,30,&text,13,ink,level==1,false);s.hits.push((c.rect(8,y,234,30),cmd));}
 button(c,s,16,h-64,58,28,"Prev",Cmd::OutlinePrev,action_bg,ink,false);c.label(80,h-64,90,28,&format!("{}/{}",s.outline_page+1,pages),12,muted,false,true);button(c,s,176,h-64,58,28,"Next",Cmd::OutlineNext,action_bg,ink,false);
}
fn draw_template_gallery(c:&Canvas,s:&mut State,w:i32,h:i32,bg:u32,toolbar:u32,ink:u32,muted:u32,action_bg:u32){
    use crate::templates as t;let edge=theme(s.dark).edge;
    c.box_fill(0,tabs::STRIP,w,h-tabs::STRIP,bg,0);
    button(c,s,28,72,34,34,"←",Cmd::TemplateBack,bg,ink,false);c.label(72,68,300,42,"Templates",24,ink,true,false);c.box_fill(w-310,78,282,29,toolbar,4);
    let mut x=28;
    for (i,cat) in t::CATEGORIES.iter().enumerate(){let bw=c.width(cat,12,600)+26;button(c,s,x,122,bw,30,cat,Cmd::TemplateCategory(i),bg,ink,s.template_category==i);x+=bw+4;}
    button(c,s,w-156,122,128,30,"Save as template",Cmd::TemplateSave,action_bg,ink,false);button(c,s,w-306,122,142,30,"Open template file",Cmd::TemplateCustom,action_bg,ink,false);
    let query=unsafe{let mut b=[0u16;256];let n=GetWindowTextW(s.template_search,b.as_mut_ptr(),256).max(0) as usize;String::from_utf16_lossy(&b[..n])};
    let ids=t::matching(s.template_category,&query);let cols=((w-56+22)/190).clamp(3,8);let pw=(w-56-22*(cols-1))/cols;let ph=pw*5/4;let step=ph+58;let rows=((h-172-44)/step).max(1);let per_page=(rows*cols) as usize;let pages=ids.len().div_ceil(per_page).max(1);s.template_page=s.template_page.min(pages-1);
    for (pos,&id) in ids.iter().skip(s.template_page*per_page).take(per_page).enumerate(){
        let item=&t::TEMPLATES[id];let bx=28+(pos as i32%cols)*(pw+22);let by=172+(pos as i32/cols)*step;let cmd=Cmd::TemplatePick(id);let hot=s.hover==Some(cmd);
        extras::sheet(c,bx,by,pw,ph,Some(id),if hot{theme(s.dark).accent}else{edge});if hot{c.outline(bx-2,by-2,pw+4,ph+4,1,theme(s.dark).accent);}
        c.label(bx,by+ph+6,pw,21,item.name,13,ink,true,false);c.label(bx,by+ph+26,pw,18,item.subtitle,11,muted,false,false);s.hits.push((c.rect(bx,by,pw,ph+46),cmd));
    }
    if ids.is_empty(){c.label(28,190,w-56,60,"No templates match your search.",14,muted,false,false);}
    if pages>1{c.label(28,h-42,340,30,&format!("Page {} of {}",s.template_page+1,pages),12,muted,false,false);button(c,s,w-204,h-42,84,30,"Previous",Cmd::TemplatePrev,action_bg,ink,false);button(c,s,w-112,h-42,84,30,"Next",Cmd::TemplateNext,action_bg,ink,false);}
}
fn template_dir()->io::Result<PathBuf>{let dir=PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or_else(||io::Error::other("Local app data unavailable"))?).join("RustOfficeSuite").join("Templates");fs::create_dir_all(&dir)?;std::result::Result::Ok(dir)}
unsafe fn load_template(s:&mut State,d:&Document)->io::Result<()>{unsafe{
    s.loading=true;let result=load_document(s.edit,d);s.loading=false;result?;slides::leave(s);sheets::leave(s);pdfs::leave(s);
    s.origin=None;s.track=false;s.painter=None;clear_snapshot(s);s.encrypted=false;s.parts=d.parts.clone();s.setup=parts_geometry(d.setup,&s.parts);s.parts_panel=false;s.link_panel=false;s.search=false;s.outline_dirty=true;s.outline_page=0;s.path=None;s.protected=None;s.preview=false;s.search=false;s.gallery=false;s.page=0;s.pages.clear();s.dirty=true;s.status="New document from template. Save a separate copy.".into();
    send(s.edit,EM_EMPTYUNDOBUFFER,0,0);select_range(s.edit,0,0);count(s);std::result::Result::Ok(())
}}
unsafe fn popup(hwnd:HWND,items:&[&str])->Option<usize>{unsafe{dropdown::simple(hwnd,items,None,None)}}
unsafe fn apply_indent(edit:HWND,n:usize){unsafe{
 let mut cur=pf();send(edit,EM_GETPARAFORMAT,0,&mut cur as *mut _ as isize);
 let mut f=pf();f.mask=7;
 let mut left=(cur.start+cur.offset).clamp(0,4320);let mut first=(-cur.offset).clamp(-4320,4320);let mut right=cur.right.clamp(0,4320);
 match n{0=>left=(left+360).min(4320),1=>left=(left-360).max(0),2=>first=360,3=>{left=left.max(360);first=-360;},4=>right=(right+360).min(4320),5=>right=(right-360).max(0),_=>{left=0;right=0;first=0;}}
 first=first.max(-left);f.start=left+first;f.offset=-first;f.right=right;send(edit,EM_SETPARAFORMAT,0,&f as *const _ as isize);
}}
unsafe fn apply_swatch(edit:HWND,highlight:bool,color:Option<u32>){unsafe{let mut f=cf();f.mask=if highlight{CFM_BACKCOLOR}else{CFM_COLOR};if let Some(c)=color{if highlight{f.background=rgb(c);}else{f.color=rgb(c);}}else{f.effects=f.mask;}send(edit,EM_SETCHARFORMAT,1,&f as *const _ as isize);}}
unsafe fn apply_effect(edit:HWND,n:usize){unsafe{
 let mut f=cf();
 match n{0..=4=>{f.mask=CFM_BACKCOLOR;if n==4{f.effects=CFM_BACKCOLOR;}else{f.background=rgb([0xffff00,0xb9f5cd,0xffc9db,0xbde4ff][n]);}},5..=7=>{f.mask=CFM_SCRIPT;f.effects=[0x20000,0x10000,0][n-5];},_=>{authored_font(edit,"Calibri");f.mask=FORMAT_MASK;f.effects=CFM_BACKCOLOR|CFM_COLOR;f.height=240;for(d,v)in f.face.iter_mut().zip(wide("Calibri")){*d=v;}}}
 send(edit,EM_SETCHARFORMAT,1,&f as *const _ as isize);
}}
fn caret_page(s:&State)->usize{pages::frame_of(s,unsafe{selection(s.edit)}.min)}
unsafe fn ensure_pages(s:&mut State){unsafe{
    if s.pages.is_empty(){s.layout_pending=false;s.view_area=None;let dc=GetDC(null_mut());if dc.is_null(){return;}let t=std::time::Instant::now();
        match pages::flow(s.edit,s.setup){Some(p)=>s.pages=p,None=>s.pages=vec![Range{min:0,max:pages::text_length(s.edit)}]}
        ReleaseDC(null_mut(),dc);let _=t;pages::loaded(s);s.view.active=pages::frame_of(s,selection(s.edit).max);
    }
}}
unsafe fn navigate_page(hwnd:HWND,s:&mut State,delta:i32){unsafe{
    ensure_pages(s);let count=s.pages.len();if count==0{return;}let current=if s.preview{s.page}else{caret_page(s)};let step=if s.view.across&&!s.preview{2}else{1};
    s.page=(current as i32+delta*step).clamp(0,count as i32-1) as usize;s.preview_scroll=0;if !s.preview{pages::go_to_sheet(hwnd,s,s.page);SetFocus(typing_place(s));}InvalidateRect(hwnd,null(),0);
}}
fn logical_size(hwnd:HWND)->(i32,i32,i32){unsafe{let mut rc:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut rc);let dpi=GetDpiForWindow(hwnd).max(96) as i32;(rc.right*96/dpi,rc.bottom*96/dpi,dpi)}}
/// Commands that only restyle the selection keep the page map and measure locally.
fn restyles(cmd:Cmd)->bool{matches!(cmd,Cmd::Bold|Cmd::Italic|Cmd::Underline|Cmd::Strike|Cmd::Color|Cmd::Effects|Cmd::Position|Cmd::ClearFormat|Cmd::Font|Cmd::Size|Cmd::Left|Cmd::Center|Cmd::Right|Cmd::Justify|Cmd::Spacing|Cmd::Indent|Cmd::Flow|Cmd::List|Cmd::Para(_)|Cmd::StylePick(_)|Cmd::Symbol)}
/// Commands that leave the text and its layout alone.
fn passive(cmd:Cmd)->bool{matches!(cmd,Cmd::Aloud|Cmd::FullScreen|Cmd::WordCount|Cmd::AutoText|Cmd::GoTo|Cmd::FindCase|Cmd::FindWord|Cmd::PrevPage|Cmd::NextPage|Cmd::OutlinePrev|Cmd::OutlineNext|Cmd::OutlineJump(_)|Cmd::Outline|Cmd::Find|Cmd::FindNext|Cmd::Copy|Cmd::Save|Cmd::SaveAs|Cmd::Pdf|Cmd::Print|Cmd::Link|Cmd::LinkCancel|Cmd::LinkOpen|Cmd::PageParts|Cmd::PartsNumber|Cmd::PartsAlign|Cmd::PartsCancel|Cmd::Painter|Cmd::Templates|Cmd::TemplateBack|Cmd::TemplatePrev|Cmd::TemplateNext|Cmd::TemplateCategory(_)|Cmd::TemplateSave|Cmd::Preview|Cmd::Track|Cmd::StyleCapture|Cmd::StyleReset)}
unsafe fn finish(hwnd:HWND,s:&mut State){unsafe{s.outline_dirty=true;s.dirty=true;count(s);layout(hwnd,s);SetFocus(typing_place(s));InvalidateRect(hwnd,null(),0);}}
unsafe fn command(hwnd:HWND,p:*mut State,cmd:Cmd){unsafe{
    (*p).view.changing+=1;command_inner(hwnd,p,cmd);
    if IsWindow(hwnd)!=0&&tabs::state(hwnd)==p{(*p).view.changing-=1;if (*p).view.changing==0&&!(*p).edit.is_null(){let r=selection((*p).edit);let near=!passive(cmd)||matches!(cmd,Cmd::FindNext|Cmd::OutlineJump(_));if near{pages::sync(hwnd,&mut *p,!matches!(cmd,Cmd::ZoomIn|Cmd::ZoomOut|Cmd::ZoomMenu|Cmd::Across|Cmd::Min|Cmd::Max|Cmd::Tab(_)|Cmd::Ruler|Cmd::StylePanel|Cmd::File));}let _=r;}}
}}
unsafe fn command_inner(hwnd:HWND,p:*mut State,cmd:Cmd){unsafe{
    let edit=(*p).edit;if (*p).sums.is_some()&&matches!(cmd,Cmd::Save|Cmd::SaveAs|Cmd::Print|Cmd::Pdf|Cmd::Preview|Cmd::File|Cmd::Close){fields::recalc(&mut *p);}
    if matches!(cmd,Cmd::Header|Cmd::Footer)&&(*p).deck.is_none()&&!(*p).apart(){let page=if (*p).inner.is_some(){(*p).inner.as_ref().unwrap().page}else{ensure_pages(&mut *p);caret_page(&*p)};hf::enter(hwnd,p,page,cmd==Cmd::Footer);InvalidateRect(hwnd,null(),0);return;}
    if let Cmd::Head(c)=cmd{hf::act(hwnd,p,c);InvalidateRect(hwnd,null(),0);return;}
    if (*p).inner.is_some()&&!hf::stays(cmd){if hf::body_only(cmd){(*p).status="This belongs into the text of the document. Press Esc first.".into();InvalidateRect(hwnd,null(),0);return;}hf::leave(hwnd,p);}
    if matches!(cmd,Cmd::FilePage(_)|Cmd::FileProtect)&&!(*p).file_menu.open{command(hwnd,p,Cmd::File);}
    if cmd==Cmd::File{if !sheets::settle(hwnd,p)||!pdfs::settle(hwnd,p){return;}let s=&mut *p;s.file_menu.open=!s.file_menu.open;s.hover=None;if s.file_menu.open{s.file_menu.page=file_menu::Page::Files;s.file_menu.list=0;s.file_menu.offset=0;s.file_menu.message.clear();SetWindowTextW(s.file_menu.search,wide("").as_ptr());file_menu::load(s);}layout(hwnd,s);SetFocus(if s.file_menu.open{hwnd}else{typing_place(s)});InvalidateRect(hwnd,null(),0);return;}
    if (*p).file_menu.open{let s=&mut *p;match cmd{
       Cmd::FileProtect=>{if let Err(e)=protect::protect(hwnd,s){MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Protect document").as_ptr(),MB_ICONERROR);}InvalidateRect(hwnd,null(),0);return;},
       Cmd::FileUnlock=>{if let Some(path)=protect::pick(hwnd,false,"","rosx","Encrypted Rust Office documents (*.rosx)\0*.rosx\0\0"){match tabs::open(hwnd,&path){std::result::Result::Ok(_)=>return,Err(e)=>{MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Unlock document").as_ptr(),MB_ICONERROR);}}}layout(hwnd,&mut *p);InvalidateRect(hwnd,null(),0);return;},
       Cmd::FilePage(page)=>{s.file_menu.page=page;s.file_menu.message.clear();layout(hwnd,s);SetFocus(hwnd);InvalidateRect(hwnd,null(),0);return;},
       Cmd::FileList(i)=>{s.file_menu.list=i.min(2);if i==2{file_menu::refresh_shared(&mut s.file_menu);}s.file_menu.offset=0;InvalidateRect(hwnd,null(),0);return;},
       Cmd::FileScroll(dir)=>{let(w,h,_)=logical_size(hwnd);let(_,_,_,ph)=file_menu::dimensions(w,h);let step=((ph-345)/49).max(1)as usize;s.file_menu.offset=if dir<0{s.file_menu.offset.saturating_sub(step)}else{s.file_menu.offset.saturating_add(step)};InvalidateRect(hwnd,null(),0);return;},
       Cmd::FileStar(i)=>{if let Some(path)=s.file_menu.shown.get(i).cloned(){if let Err(e)=s.file_menu.toggle(&path){MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Favourites").as_ptr(),MB_ICONERROR);}}InvalidateRect(hwnd,null(),0);return;},
       Cmd::FileRecent(i)=>{let path=s.file_menu.shown.get(i).cloned();if let Some(path)=path{if !path.is_file(){MessageBoxW(hwnd,wide("The document cannot be found at its recorded location.").as_ptr(),wide("Open recent").as_ptr(),MB_ICONWARNING);return;}match tabs::open(hwnd,&path){std::result::Result::Ok(_)=>return,Err(e)=>{MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Open recent").as_ptr(),MB_ICONERROR);}}}layout(hwnd,&mut *p);if !(*p).file_menu.open{SetFocus(typing_place(&*p));}InvalidateRect(hwnd,null(),0);return;},
       Cmd::FileCloseDoc=>{(*p).file_menu.open=false;tabs::close(hwnd);return;},
       Cmd::FileTheme=>{let dark=!s.dark;super::appearance(dark);return;},
       Cmd::FileToggleRuler=>{s.ruler=!s.ruler&&s.deck.is_none()&&!s.apart();layout(hwnd,s);InvalidateRect(hwnd,null(),0);return;},
       Cmd::FileResetZoom=>{sheets::whole(s);s.zoom=if s.deck.is_some(){0}else{100};s.preview_zoom=0;layout(hwnd,s);InvalidateRect(hwnd,null(),0);return;},
       Cmd::FileShare(i)=>{match file_menu::share_action(hwnd,s,i){std::result::Result::Ok(Some(msg))=>{s.file_menu.message=msg.clone();MessageBoxW(hwnd,wide(&msg).as_ptr(),wide("Share").as_ptr(),MB_OK);},std::result::Result::Ok(None)=>{},Err(e)=>{MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Share failed").as_ptr(),MB_ICONERROR);}}InvalidateRect(hwnd,null(),0);return;},
       Cmd::FileExport(i)=>{match file_menu::export_copy(hwnd,s,i){std::result::Result::Ok(Some(path))=>{s.file_menu.message=format!("Exported {}",path.display());MessageBoxW(hwnd,wide(&s.file_menu.message).as_ptr(),wide("Export complete").as_ptr(),MB_OK);},std::result::Result::Ok(None)=>{},Err(e)=>{s.file_menu.message=e.to_string();MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Export failed").as_ptr(),MB_ICONERROR);}}InvalidateRect(hwnd,null(),0);return;},
       Cmd::Min|Cmd::Max|Cmd::Close=>{},
       _=>{s.file_menu.open=false;layout(hwnd,s);}
    }}
    if (*p).encrypted&&matches!(cmd,Cmd::Pdf|Cmd::Print|Cmd::TemplateSave|Cmd::Compare|Cmd::MailMerge){if MessageBoxW(hwnd,wide("This operation can create or reveal unencrypted document contents. Continue?").as_ptr(),wide("Encrypted document").as_ptr(),MB_YESNO|MB_DEFBUTTON2|MB_ICONWARNING)!=IDYES{return;}}
    if (*p).link_panel&&!matches!(cmd,Cmd::Link|Cmd::LinkApply|Cmd::LinkOpen|Cmd::LinkCancel|Cmd::Min|Cmd::Max){(*p).link_panel=false;}if (*p).preview&&matches!(cmd,Cmd::Case|Cmd::DateTime|Cmd::SortText|Cmd::Tick|Cmd::Form|Cmd::Obj(_)|Cmd::Grid(_)|Cmd::Diagram|Cmd::Equation|Cmd::Chart|Cmd::TextBox|Cmd::Painter|Cmd::Para(_)|Cmd::Flow|Cmd::BlankPage|Cmd::Symbol|Cmd::Caption|Cmd::Cut|Cmd::Copy|Cmd::PasteText|Cmd::Note|Cmd::Citation|Cmd::Comment|Cmd::Shape|Cmd::Spell|Cmd::Grammar|Cmd::StylePick(_)|Cmd::StyleCapture|Cmd::Undo|Cmd::Redo|Cmd::Bold|Cmd::Italic|Cmd::Underline|Cmd::Strike|Cmd::Effects|Cmd::Position|Cmd::ClearFormat|Cmd::Font|Cmd::Size|Cmd::Left|Cmd::Center|Cmd::Right|Cmd::Justify|Cmd::Spacing|Cmd::Indent|Cmd::Color|Cmd::Picture|Cmd::Table|Cmd::PageBreak|Cmd::List){(*p).status="Switch to Edit document to format text.".into();InvalidateRect(hwnd,null(),0);return;}
    if things::format(hwnd,p,cmd){if IsWindow(hwnd)!=0{InvalidateRect(hwnd,null(),0);}return;}
    if (*p).deck.is_some()&&slides::command_for(hwnd,p,cmd){return;}if (*p).book.is_some()&&sheets::command_for(hwnd,p,cmd){return;}if (*p).pdf.is_some()&&pdfs::command_for(hwnd,p,cmd){return;}
    match cmd{
        Cmd::TabPick(i)=>{if let Some(h)=tabs::group(hwnd).get(i).copied(){tabs::activate(h);}return;},Cmd::TabClose(i)=>{if let Some(h)=tabs::group(hwnd).get(i).copied(){tabs::close(h);}return;},
        Cmd::TabNew=>{if let Some(n)=dropdown::simple(hwnd,&FRESH,None,Some(Cmd::TabNew)){if n==4{command(hwnd,p,Cmd::Open);}else{command(hwnd,p,Cmd::Fresh(n as u8,0));}}return;},
        Cmd::Fresh(kind,n)=>{(*p).file_menu.open=false;layout(hwnd,&mut *p);if let Err(e)=tabs::in_tab(hwnd,true,|s|fresh(s,kind,n)){(*p).status=e.to_string();}InvalidateRect(hwnd,null(),0);return;},
        Cmd::Shelf(kind)=>{if super::shelf(Module::ALL[kind as usize%4]){(*p).file_menu.open=false;layout(hwnd,&mut *p);tabs::to_start(hwnd);}return;},
        Cmd::New=>{let deck=(*p).deck.is_some();let book=(*p).book.is_some();let pdf=(*p).pdf.is_some();if let Err(e)=tabs::in_tab(hwnd,true,|s|{if deck{return slides::blank(s,0);}if book{return sheets::blank_book(s,0);}if pdf{return pdfs::fresh(s,0);}blank(s);std::result::Result::Ok(())}){(*p).status=e.to_string();InvalidateRect(hwnd,null(),0);}return;},
        Cmd::Separate=>{if !tabs::detach(hwnd,None){(*p).status="This document already has its own window.".into();InvalidateRect(hwnd,null(),0);}return;},Cmd::MergeAll=>{tabs::merge_all(hwnd);return;},
        Cmd::ToolsLeft|Cmd::ToolsRight=>{(*p).shift+=if cmd==Cmd::ToolsLeft{-260}else{260};(*p).shift=(*p).shift.max(0);InvalidateRect(hwnd,null(),0);return;},
        Cmd::SideBySide=>{if let Err(e)=tabs::side_by_side(hwnd){(*p).status=e.to_string();InvalidateRect(hwnd,null(),0);}return;},Cmd::Together=>{let f=GetParent(hwnd);let v=!frame::together(f);frame::set_together(f,v);tabs::refresh();return;},
        Cmd::Across=>{let s=&mut *p;s.view.across=!s.view.across;let at=pages::visible_sheet(hwnd,s);layout(hwnd,s);let _=at;pages::sync(hwnd,s,true);InvalidateRect(hwnd,null(),0);return;},
        Cmd::Columns=>{if let Some(n)=popup(hwnd,&["One column","Two columns","Three columns"]){let s=&mut *p;let q=PageSetup{columns:n as u8+1,..here(s)};if !q.valid(){s.status="The page is too narrow for that many columns.".into();}else{s.status=String::from(set_here(s,q));}}},
        Cmd::Breaks=>{if let Some(n)=popup(hwnd,&["Page break","New section on the next page","New section on the same page","New section on an even page","New section on an odd page","Join this section with the one before"]){let done=match n{0=>{command(hwnd,p,Cmd::PageBreak);return;},5=>review::join_section(&mut *p),n=>review::section_break(&mut *p,n as u8-1)};let s=&mut *p;s.status=match done{std::result::Result::Ok(())=>{s.dirty=true;if n==5{"The sections are one again."}else{"New section. Page size, margins and columns now apply to this section only."}.into()},Err(e)=>e.to_string()};s.pages.clear();ensure_pages(s);if n<5{pages::present(hwnd,s);}}},
        Cmd::Aloud=>{voice::button(hwnd,&mut *p);return;},Cmd::FullScreen=>{let on=frame::full_screen(frame::root(hwnd));(*p).status=if on{"Full screen. Press F11 to go back.".into()}else{String::new()};InvalidateRect(hwnd,null(),0);return;},
        Cmd::WordCount=>{words::count_box(hwnd,&mut *p);return;},Cmd::AutoText=>{if let Some(t)=words::options(hwnd){(*p).status=t;}InvalidateRect(hwnd,null(),0);return;},
        Cmd::FindCase|Cmd::FindWord=>{(*p).find_flags^=if cmd==Cmd::FindCase{4}else{2};InvalidateRect(hwnd,null(),0);return;},
        Cmd::GoTo=>{let s=&mut *p;ensure_pages(s);let n=s.pages.len().max(1);if let Some(v)=forms::ask(hwnd,"Go to page",&format!("1 to {n}"),&[forms::Field::Line("Page",(caret_page(s)+1).to_string())]){match v[0].trim().parse::<usize>(){std::result::Result::Ok(k) if (1..=n).contains(&k)=>{s.page=k-1;s.preview_scroll=0;if !s.preview{pages::go_to_sheet(hwnd,s,k-1);SetFocus(typing_place(s));}s.status.clear();},_=>s.status=format!("Enter a page from 1 to {n}.")}}InvalidateRect(hwnd,null(),0);return;},
        Cmd::Case=>{let Some(n)=dropdown::simple(hwnd,&words::CASES,None,Some(cmd)) else{return};if words::case(edit,n){(*p).dirty=true;}else{(*p).status="Select some text first.".into();}},
        Cmd::DateTime=>{if !words::date(hwnd,edit){return;}(*p).dirty=true;},
        Cmd::SortText=>{let Some(n)=dropdown::simple(hwnd,&["A to Z, smallest first","Z to A, largest first"],None,Some(cmd)) else{return};if things_in_table(&*p){grid_ui::sort(&mut *p,n==1,true);}else{(*p).status=match words::sort(&mut *p,n==1){std::result::Result::Ok(())=>String::new(),Err(e)=>e.to_string()};}},
        Cmd::Form=>{fields::insert(hwnd,p);},
        Cmd::Tick=>{send(edit,0xc2,1,wide("\u{2610} ").as_ptr() as isize);(*p).dirty=true;(*p).status="Click the box to tick it.".into();},
        Cmd::Chart=>things::new_chart(hwnd,p),Cmd::Diagram=>things::new_diagram(hwnd,p),Cmd::Equation=>things::new_equation(hwnd,p),
        Cmd::TextBox=>{if let Some(n)=dropdown::boxes(hwnd,cmd){things::add_box(hwnd,p,n);}return;},
        Cmd::Obj(ob)=>{let v=(*p).things.version;things::act(hwnd,p,ob);if (*p).things.version==v{InvalidateRect(hwnd,null(),0);return;}},
        Cmd::Grid(go)=>grid_ui::act(hwnd,p,go),
        Cmd::Envelope=>{extras::envelope(hwnd,&mut *p);return;},Cmd::Changes=>{extras::changes(hwnd,&mut *p);},
        Cmd::Header|Cmd::Footer|Cmd::Head(_)|Cmd::Sl(_)|Cmd::Sh(_)|Cmd::Pd(_)|Cmd::Pd(_)=>return,
        Cmd::Track=>{let s=&mut *p;let on=!s.track;if let Err(e)=review::set_tracking(s,on){s.status=format!("Track changes could not be switched: {e}");}},
        Cmd::TrackAccept|Cmd::TrackReject=>{let accept=cmd==Cmd::TrackAccept;if MessageBoxW(hwnd,wide(if accept{"Accept every tracked change in this document? This clears the undo history."}else{"Reject every tracked change in this document, including your own recorded edits? This clears the undo history."}).as_ptr(),wide("Tracked changes").as_ptr(),MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2)!=IDYES{return;}
            let s=&mut *p;match review::resolve_all(s,accept){std::result::Result::Ok(true)=>{},std::result::Result::Ok(false)=>s.status="There are no tracked changes.".into(),Err(e)=>s.status=format!("Tracked changes were not updated: {e}")}},
        Cmd::Painter=>{let s=&mut *p;if s.painter.take().is_none(){s.painter=Some(review::pick_up(edit));s.status="Select the text to format. Press Esc to cancel.".into();}else{s.status.clear();}},
        Cmd::Flow=>{if let Some(n)=popup(hwnd,&["Keep with next paragraph (on/off)","Keep lines together (on/off)","Normal paragraph flow"]){review::flow(edit,n);(*p).dirty=true;(*p).status="Paragraph flow updated.".into();}},
        Cmd::BlankPage=>{match review::blank_page(edit){std::result::Result::Ok(())=>{(*p).dirty=true;(*p).status="Blank page inserted.".into();},Err(e)=>(*p).status=e.to_string()}},
        Cmd::Symbol=>{if let Some(n)=popup(hwnd,review::SYMBOLS){review::symbol(edit,n);(*p).dirty=true;}},
        Cmd::Caption=>{if let Some(n)=popup(hwnd,&review::CAPTIONS){match review::caption(edit,n){std::result::Result::Ok(k)=>{(*p).dirty=true;(*p).status=format!("{} {k} added. Type its caption.",review::CAPTIONS[n]);},Err(e)=>(*p).status=e.to_string()}}},
        Cmd::Cut|Cmd::Copy|Cmd::PasteText=>{match cmd{Cmd::Cut|Cmd::Copy=>{things::copied(edit);send(edit,if cmd==Cmd::Cut{WM_CUT}else{WM_COPY},0,0);things::copy_done();},_=>extras::paste(&mut *p)}},
        Cmd::Compare=>{match advanced::compare_copy(hwnd,&mut *p){std::result::Result::Ok(Some(v))=>(*p).status=v,std::result::Result::Ok(None)=>{},Err(e)=>{(*p).status=e.to_string();MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Compare versions").as_ptr(),MB_ICONERROR);}}},
        Cmd::Watermark=>{if let Some(i)=popup(hwnd,&["No watermark","DRAFT","CONFIDENTIAL","SAMPLE","DO NOT COPY"]){let s=&mut *p;let t=["","DRAFT","CONFIDENTIAL","SAMPLE","DO NOT COPY"][i];if s.parts.locked{s.status="The headers of this file cannot be changed.".into();InvalidateRect(hwnd,null(),0);return;}if s.parts.pool.is_empty(){s.parts.watermark=t.into();s.setup=parts_geometry(s.setup,&s.parts);}else{hf::watermark(s,t);}s.dirty=true;s.pages.clear();s.status=if i==0{"Watermark removed."}else{"Watermark added to every page."}.into();}},
        Cmd::Note|Cmd::Comment|Cmd::Citation=>{let marker=match cmd{Cmd::Note=>{let Some(n)=popup(hwnd,&["Footnote","Endnote"])else{return};if n==0{"[[Footnote: Enter note text]]"}else{"[[Endnote: Enter note text]]"}},Cmd::Comment=>"[[Comment: Enter comment text]]",_=>{let Some(n)=popup(hwnd,&["Author-date citation","Bibliography entry"])else{return};if n==0{"(Author, Year)"}else{"Author. (Year). Title. Publisher."}}};let sel=selection(edit);select_range(edit,sel.max,sel.max);send(edit,0xc2,1,wide(marker).as_ptr() as isize);if let Some(start)=marker.find("Enter "){select_range(edit,sel.max+start as i32,sel.max+marker.len() as i32-2);}else{select_range(edit,sel.max,sel.max+marker.len() as i32);}(*p).dirty=true;(*p).status=if cmd==Cmd::Citation{"Replace the selected citation or bibliography placeholder with source details."}else{"Edit marker text; DOCX export converts it to a real note or point comment."}.into();},
        Cmd::Shape=>{if let Some(name)=dropdown::shapes(hwnd,cmd,true){things::new_shape(hwnd,p,name);}return;},
        Cmd::MailMerge=>{match advanced::mail_merge(hwnd,&mut *p){std::result::Result::Ok(Some(message))=>{(*p).status=message.clone();MessageBoxW(hwnd,wide(&message).as_ptr(),wide("Mail merge complete").as_ptr(),MB_OK);},std::result::Result::Ok(None)=>{},Err(e)=>{(*p).status=e.to_string();MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Mail merge").as_ptr(),MB_ICONERROR);}}},
        Cmd::Spell|Cmd::Grammar=>{if let Err(e)=advanced::proof(hwnd,&mut *p,cmd==Cmd::Spell){(*p).status=e.to_string();MessageBoxW(hwnd,wide(&e.to_string()).as_ptr(),wide("Proofing").as_ptr(),MB_ICONERROR);}},
        Cmd::File|Cmd::FileShare(_)|Cmd::FileProtect|Cmd::FileUnlock|Cmd::FilePage(_)|Cmd::FileList(_)|Cmd::FileRecent(_)|Cmd::FileStar(_)|Cmd::FileScroll(_)|Cmd::FileCloseDoc|Cmd::FileTheme|Cmd::FileToggleRuler|Cmd::FileResetZoom|Cmd::FileExport(_)=>return,
        Cmd::Tab(n)=>{let s=&mut *p;s.tab=if s.deck.is_some(){n.min(13)}else if s.book.is_some(){n.min(18)}else if s.inner.is_some(){n.min(9)}else{n.min(8)};s.parts_panel=false;s.search=false;s.link_panel=false;layout(hwnd,s);InvalidateRect(hwnd,null(),0);return;},
        Cmd::StylePick(n)=>{presets::apply(edit,n,&(*p).presets);(*p).dirty=true;},
        Cmd::StylePanel=>{let s=&mut *p;s.style_panel=!s.style_panel;if s.style_panel{s.outline=false;}layout(hwnd,s);InvalidateRect(hwnd,null(),0);return;},
        Cmd::StyleCapture=>{if let Some(n)=popup(hwnd,&presets::NAMES){match presets::capture(edit){std::result::Result::Ok(v)=>{let s=&mut *p;let mut bank=s.presets.clone();if bank.update(n,Some(v)){match bank.save(){std::result::Result::Ok(())=>{s.presets=bank;s.status=format!("{} preset saved.",presets::NAMES[n]);},Err(e)=>s.status=format!("Could not save preset: {e}")}}},Err(e)=>(*p).status=e.to_string()}}},
        Cmd::StyleReset=>{if let Some(n)=popup(hwnd,&presets::NAMES){let s=&mut *p;let mut bank=s.presets.clone();bank.update(n,None);match bank.save(){std::result::Result::Ok(())=>{s.presets=bank;s.status=format!("{} reset to default.",presets::NAMES[n]);},Err(e)=>s.status=format!("Could not reset preset: {e}")}}},
        Cmd::Ruler=>{(*p).ruler=!(*p).ruler;layout(hwnd,&mut *p);InvalidateRect(hwnd,null(),0);return;},
        Cmd::ZoomIn|Cmd::ZoomOut|Cmd::ZoomMenu=>{let s=&mut *p;let mut rc:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut rc);let dpi=GetDpiForWindow(hwnd).max(96) as i32;let w=rc.right*96/dpi;let h=rc.bottom*96/dpi;let cur=displayed_zoom(s,w,h);let val=if cmd==Cmd::ZoomMenu{popup(hwnd,&["Fit to window","50%","75%","100%","120%","150%","200%"]).map(|i|[0,50,75,100,120,150,200][i])}else{Some((cur+if cmd==Cmd::ZoomIn{10}else{-10}).clamp(25,200))};if let Some(v)=val{if s.preview{s.preview_zoom=v;s.preview_scroll=0;layout(hwnd,s);}else{let at=pages::anchor(hwnd,s);s.zoom=v;layout(hwnd,s);pages::restore(hwnd,s,at);}InvalidateRect(hwnd,null(),0);}return;},
        Cmd::Home if !(*p).owner.is_null()=>{tabs::to_start(hwnd);return;},
        Cmd::Home|Cmd::Close=>{PostMessageW(GetParent(hwnd),WM_CLOSE,0,0);return;},
        Cmd::Pdf=>{if let Some(path)=specific_dialog(hwnd,true,None){if ext(&path)!="pdf"{(*p).status="Choose a PDF filename.".into();}else{(*p).status=match export_pdf(edit,(*p).setup,&(*p).parts,&path){std::result::Result::Ok(())=>"PDF exported with searchable text.".into(),Err(e)=>format!("PDF export failed: {e}")};}}},
        Cmd::Print=>{(*p).status=match print_document(hwnd,edit,(*p).setup,&(*p).parts){std::result::Result::Ok(true)=>"Print job submitted.".into(),std::result::Result::Ok(false)=>"Print cancelled.".into(),Err(e)=>format!("Print failed: {e}")};},
        Cmd::Recover=>{if let std::result::Result::Ok(dir)=recovery_dir(){if let Some(path)=specific_dialog(hwnd,false,Some(&dir)){if (*p).recovery.as_ref().is_some_and(|r|same_path(r,&path)){(*p).status="This is the current document recovery copy. Use Save As instead.".into();}else{match tabs::in_tab(hwnd,false,|s|{open_input(s,&path)?;s.dirty=true;s.status="Recovery opened. Use Save As to keep it as a document.".into();std::result::Result::Ok(())}){std::result::Result::Ok(_)=>return,Err(e)=>(*p).status=format!("Recovery failed: {e}")}}}}},
        Cmd::Min=>{ShowWindow(frame::root(hwnd),SW_MINIMIZE);return},
        Cmd::Max=>{let f=frame::root(hwnd);if frame::is_full(f){frame::full_screen(f);(*p).status.clear();InvalidateRect(hwnd,null(),0);return;}ShowWindow(f,if IsZoomed(f)!=0{SW_RESTORE}else{SW_MAXIMIZE});return},
        Cmd::Templates=>{(*p).parts_panel=false;(*p).link_panel=false;(*p).gallery=!(*p).gallery;(*p).template_page=0;},
        Cmd::TemplateBack=>{(*p).gallery=false;},
        Cmd::TemplateCategory(n)=>{(*p).template_category=n;(*p).template_page=0;},
        Cmd::TemplatePrev=>{(*p).template_page=(*p).template_page.saturating_sub(1);},
        Cmd::TemplateNext=>{(*p).template_page+=1;},
        Cmd::TemplatePick(n)=>{if let Some(d)=crate::templates::build(n){if let Err(e)=tabs::in_tab(hwnd,false,|s|load_template(s,&d)){(*p).status=format!("Template failed: {e}");}}return;},
        Cmd::TemplateCustom=>{if let std::result::Result::Ok(dir)=template_dir(){if let Some(path)=template_dialog(hwnd,false,&dir){match docx::read_docx(&path){std::result::Result::Ok(d)=>{if let Err(e)=tabs::in_tab(hwnd,false,|s|load_template(s,&d)){(*p).status=format!("Template failed: {e}");}return;},Err(e)=>{MessageBoxW(hwnd,wide(&format!("Could not open template: {e}")).as_ptr(),wide("Template").as_ptr(),MB_ICONERROR);}}}}},
        Cmd::TemplateSave=>{if let std::result::Result::Ok(dir)=template_dir(){if let Some(path)=template_dialog(hwnd,true,&dir){let result=if ext(&path)!="docx"{Err(io::Error::other("Use the .docx extension"))}else if (*p).path.as_ref().is_some_and(|x|same_path(x,&path))||(*p).protected.as_ref().is_some_and(|x|same_path(x,&path)){Err(io::Error::other("Choose a separate template file"))}else{docx_output(&mut *p).map(|v|v.0).and_then(|b|docx::atomic_write(&path,&b))};let message=match result{std::result::Result::Ok(())=>"Template saved. Use Open template to create another document.".into(),Err(e)=>format!("Template save failed: {e}")};MessageBoxW(hwnd,wide(&message).as_ptr(),wide("Template").as_ptr(),MB_OK);}}},
        Cmd::Open=>{if let Some(path)=dialog(hwnd,false,""){if let Err(e)=tabs::open(hwnd,&path){(*p).status=format!("Open failed: {e}");InvalidateRect(hwnd,null(),0);}}return;},
        Cmd::Save=>{save(hwnd,p,false);},Cmd::SaveAs=>{save(hwnd,p,true);},
        Cmd::Undo|Cmd::Redo=>{let prior=raw_units(edit).ok();let changed=send(edit,if cmd==Cmd::Undo{EM_UNDO}else{EM_REDO},0,0)!=0;if changed{things::stale(edit);(*p).things.version=(*p).things.version.wrapping_add(1);}if changed&&prior.is_some()&&raw_units(edit).ok()==prior{crate::font_map::format_undo(edit as usize);}},
        Cmd::Bold|Cmd::Italic|Cmd::Underline|Cmd::Strike=>{let bit=match cmd{Cmd::Bold=>CFM_BOLD,Cmd::Italic=>CFM_ITALIC,Cmd::Strike=>CFM_STRIKE,_=>CFM_UNDERLINE};let cur=char_fmt(edit);let mut f=cf();f.mask=bit;f.effects=if cur.mask&bit!=0&&cur.effects&bit!=0{0}else{bit};send(edit,EM_SETCHARFORMAT,1,&f as *const _ as isize);(*p).dirty=true;},
        Cmd::Font=>{let fonts=things::FONTS;if let Some(n)=dropdown::fonts(hwnd,&fonts,fonts.iter().position(|f|*f==from_cf(&char_fmt(edit)).font)){let mut f=cf();f.mask=CFM_FACE;authored_font(edit,fonts[n]);for(d,v)in f.face.iter_mut().zip(wide(fonts[n])){*d=v;}send(edit,EM_SETCHARFORMAT,1,&f as *const _ as isize);(*p).dirty=true;}},
        Cmd::Size=>{let sizes=["6","7","8","9","10","11","12","13","14","15","16","18","20","22","24","26","28","32","36","40","48","60","72","96"];if let Some(n)=dropdown::simple(hwnd,&sizes,sizes.iter().position(|f|f.parse::<i32>().ok()==Some(char_fmt(edit).height/20)),Some(Cmd::Size)){let mut f=cf();f.mask=CFM_SIZE;f.height=sizes[n].parse::<i32>().unwrap_or(12)*20;send(edit,EM_SETCHARFORMAT,1,&f as *const _ as isize);(*p).dirty=true;}},
        Cmd::Spacing=>{if let Some(n)=popup(hwnd,&["Single line","1.15 lines","1.5 lines","Double line","6 pt after paragraph","12 pt after paragraph","Remove paragraph spacing"]){let mut f=pf();if n<4{f.mask=0x100;f.line_rule=5;f.line=[20,23,30,40][n];}else{f.mask=0xc0;f.after=[120,240,0][n-4];}send(edit,EM_SETPARAFORMAT,0,&f as *const _ as isize);(*p).dirty=true;}},
        Cmd::Indent=>{if let Some(n)=popup(hwnd,&["Increase left indent","Decrease left indent","First line indent","Hanging indent","Increase right indent","Decrease right indent","Reset indents"]){apply_indent(edit,n);(*p).dirty=true;}},
        Cmd::Effects=>{if let Some(color)=dropdown::highlight(hwnd,&char_fmt(edit)){apply_swatch(edit,true,color);(*p).dirty=true;}},Cmd::Position=>{if let Some(n)=dropdown::position(hwnd,&char_fmt(edit)){apply_effect(edit,n+5);(*p).dirty=true;}},Cmd::ClearFormat=>{apply_effect(edit,8);(*p).dirty=true;},
        Cmd::Color=>{if let Some(color)=dropdown::text_color(hwnd,&char_fmt(edit)){apply_swatch(edit,false,color);(*p).dirty=true;}},
        Cmd::Picture=>{let done=match dropdown::picture(hwnd){Some(0)=>{let Some(path)=picture_dialog(hwnd) else{return};things::insert_file(hwnd,&mut *p,&path)},Some(_)=>extras::paste_picture(edit,pages::frame_width(here(&*p))).map(|_|{(*p).dirty=true;}),None=>return};(*p).status=match done{std::result::Result::Ok(())=>"Picture inserted. Use the Picture tab to change it.".into(),Err(e)=>e.to_string()};},
        Cmd::Table if (*p).things.table&&(*p).deck.is_none()&&(*p).inner.is_none()=>match popup(hwnd,&["Table in this cell...","Change this table"]){Some(0)=>if let Some((rows,cols))=dropdown::table(hwnd){(*p).status=if rows==0{"Choose the number of rows and columns.".into()}else{match hf::add_grid(hwnd,p,rows,cols){std::result::Result::Ok(())=>{(*p).dirty=true;"Table inserted in the cell. Press Esc to go back to the text.".into()},Err(e)=>e.to_string()}};},Some(_)=>{(*p).tab=8;},None=>{}},
        Cmd::Table=>{if (*p).things.table{(*p).tab=8;(*p).status="Use the Table tab to change this table.".into();InvalidateRect(hwnd,null(),0);return;}
          if let Some((rows,cols))=dropdown::table(hwnd){let place=selection(edit).min;let setup=here(&*p);let done=if rows==0{extras::text_to_table(edit,&setup)}else{insert_table(edit,rows,cols,pages::frame_width(setup))};(*p).status=match done{std::result::Result::Ok(())=>{(*p).dirty=true;let at=grid_ui::first_cell(&raw_units(edit).unwrap_or_default(),place);select_range(edit,at,at);(*p).tab=8;"Table inserted. Press Tab to go to the next cell.".into()},Err(e)=>e.to_string()};}},
        Cmd::List=>{if let Err(e)=paras::list(hwnd,p){(*p).status=e.to_string();}},
        Cmd::Para(c)=>paras::run(hwnd,p,c),
        Cmd::PageBreak=>{match review::page_break(edit){std::result::Result::Ok(on)=>{(*p).dirty=true;(*p).status=if on{"New page started. Use the button again at the top of the page to remove the break."}else{"Page break removed."}.into();},Err(e)=>(*p).status=e.to_string()}(*p).pages.clear();ensure_pages(&mut *p);pages::place(hwnd,&mut *p);pages::present(hwnd,&mut *p);return finish(hwnd,&mut *p);},
        Cmd::Link=>{let s=&mut *p;s.tab=1;s.parts_panel=false;s.search=false;s.preview=false;s.link_panel=!s.link_panel;if s.link_panel{s.link_selection=selection(edit);let a=s.link_selection;let label=raw_units(edit).ok().and_then(|v|v.get(a.min as usize..a.max as usize).map(String::from_utf16_lossy)).unwrap_or_default();let is_url=docx::valid_url(&label);SetWindowTextW(s.find,wide(if is_url{""}else{&label}).as_ptr());SetWindowTextW(s.replace,wide(if is_url{&label}else{"https://"}).as_ptr());layout(hwnd,s);SetFocus(s.replace);send(s.replace,0xb1,0,-1);InvalidateRect(hwnd,null(),0);return;}},
        Cmd::LinkApply=>{let s=&mut *p;let read=|h|{let q=query(h);String::from_utf16_lossy(&q[..q.len()-1])};let label=read(s.find);let url=read(s.replace);let url=url.trim();let plain=!url.contains([':','@'])&&!url.contains(char::is_whitespace)&&url.contains('.');let url=if plain{format!("https://{url}")}else{url.to_owned()};let label=if label.trim().is_empty(){url.clone()}else{label};select_range(edit,s.link_selection.min,s.link_selection.max);match insert_link(edit,&label,&url){std::result::Result::Ok(())=>{s.link_panel=false;s.dirty=true;s.status="Web address inserted. Links are active in DOCX and HTML exports.".into();},Err(e)=>{s.status=e.to_string();InvalidateRect(hwnd,null(),0);return;}}},
        Cmd::LinkOpen=>{let q=query((*p).replace);let url=String::from_utf16_lossy(&q[..q.len()-1]);if !docx::valid_url(&url){(*p).status="Enter a valid HTTP(S) web address.".into();}else if MessageBoxW(hwnd,wide(&format!("Open this address in your browser?\n{url}")).as_ptr(),wide("Open web address").as_ptr(),MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2)==IDYES{let result=ShellExecuteW(hwnd,wide("open").as_ptr(),wide(&url).as_ptr(),null(),null(),SW_SHOWNORMAL);if result as isize<=32{(*p).status="Could not open web address.".into();}}},
        Cmd::LinkCancel=>{(*p).link_panel=false;},
        Cmd::Outline=>{(*p).outline=!(*p).outline;if (*p).outline{(*p).style_panel=false;}(*p).outline_dirty=true;(*p).outline_page=0;},
        Cmd::OutlinePrev=>{(*p).outline_page=(*p).outline_page.saturating_sub(1);},
        Cmd::OutlineNext=>{(*p).outline_page+=1;},
        Cmd::OutlineJump(i)=>{if let Some(entry)=(&(*p).outline_entries).get(i){let start=entry.start;(*p).preview=false;select_range(edit,start,start);layout(hwnd,&mut *p);SetFocus(edit);}},
        Cmd::Contents=>{let had=old_contents(&raw_units(edit).unwrap_or_default(),edit).is_some();match insert_contents(edit,(*p).setup){std::result::Result::Ok(n)=>{let s=&mut *p;s.dirty=true;s.preview=false;s.outline_dirty=true;s.status=format!("{} with {n} headings. Press Contents again after changes to bring the page numbers up to date.",if had{"Contents updated"}else{"Contents placed at the beginning"});},Err(e)=>(*p).status=e.to_string()}},
        Cmd::PageParts if !(*p).parts.pool.is_empty()||(*p).parts.locked=>{command(hwnd,p,Cmd::Header);return;}
        Cmd::PageParts=>{let s=&mut *p;s.tab=1;s.parts_panel=!s.parts_panel;s.search=false;s.link_panel=false;if s.parts_panel{SetWindowTextW(s.header_input,wide(&s.parts.header).as_ptr());SetWindowTextW(s.footer_input,wide(&s.parts.footer).as_ptr());s.draft_numbering=s.parts.numbering;s.draft_header_align=s.parts.header_align;s.draft_footer_align=s.parts.footer_align;layout(hwnd,s);SetFocus(s.header_input);InvalidateRect(hwnd,null(),0);return;}},
        Cmd::PartsNumber=>{if let Some(n)=popup(hwnd,&["No page numbers","Page X","Page X of Y"]){(*p).draft_numbering=[Numbering::None,Numbering::Page,Numbering::PageOfTotal][n];}},
        Cmd::PartsAlign=>{if let Some(n)=popup(hwnd,&["Header: left","Header: centre","Header: right","Footer: left","Footer: centre","Footer: right"]){let a=[PartAlign::Left,PartAlign::Center,PartAlign::Right][n%3];if n<3{(*p).draft_header_align=a;}else{(*p).draft_footer_align=a;}}},
        Cmd::PartsApply=>{let s=&mut *p;let read=|h|{let mut b=[0u16;201];let n=GetWindowTextW(h,b.as_mut_ptr(),201).max(0) as usize;String::from_utf16_lossy(&b[..n])};let mut parts=PageParts{header:read(s.header_input),footer:read(s.footer_input),watermark:s.parts.watermark.clone(),numbering:s.draft_numbering,header_align:s.draft_header_align,footer_align:s.draft_footer_align,..Default::default()};if !parts.has_header(){parts.header_align=PartAlign::Center;}if !parts.has_footer(){parts.footer_align=PartAlign::Center;}if let Err(e)=parts.validate(){s.status=e.to_string();}else{s.parts=parts;s.setup=parts_geometry(s.setup,&s.parts);s.dirty=true;s.parts_panel=false;s.page=0;s.pages.clear();s.status="Header and footer applied to every page.".into();}},
        Cmd::PartsCancel=>{(*p).parts_panel=false;},
        Cmd::PageSetup=>{if let Some(n)=popup(hwnd,&["A4 portrait","Letter portrait","A4 landscape","Letter landscape","Legal portrait","Legal landscape","A3 portrait","A3 landscape","A5 portrait","A5 landscape","Normal margins (1 inch)","Narrow margins (0.5 inch)","Wide margins (1.5 inch)","Moderate margins","Binding margin (wide left)","Toggle page border"]){let s=&mut *p;let mut q=here(s);if n<10{let (w,h)=[(11906,16838),(12240,15840),(16838,11906),(15840,12240),(12240,20160),(20160,12240),(16838,23811),(23811,16838),(8391,11906),(11906,8391)][n];q.width=w;q.height=h;}else if n<13{let m=[1440,720,2160][n-10];q.left=m;q.right=m;q.top=m;q.bottom=m;}else if n==13{q.left=1080;q.right=1080;q.top=1440;q.bottom=1440;}else if n==14{q.left=2160;q.right=1080;q.top=1440;q.bottom=1440;}else{q.border=!q.border;}if !q.valid(){q.left=720;q.right=720;q.top=720;q.bottom=720;}q=parts_geometry(q,&s.parts);let done=set_here(s,q);s.page=0;s.status=if done.is_empty(){"Page setup updated (DOCX)"}else{done}.into();}},
        Cmd::Preview=>{let s=&mut *p;ensure_pages(s);if s.preview{let sheet=s.page;s.preview=false;pages::go_to_sheet(hwnd,s,sheet);SetFocus(edit);}else{s.page=caret_page(s);s.preview=true;}s.search=false;s.link_panel=false;s.preview_scroll=0;s.status.clear();},
        Cmd::PrevPage=>{navigate_page(hwnd,&mut *p,-1);return;},
        Cmd::NextPage=>{navigate_page(hwnd,&mut *p,1);return;},
        Cmd::Find=>{let s=&mut *p;s.parts_panel=false;s.link_panel=false;s.search=!s.search;s.preview=false;layout(hwnd,s);if s.search{SetFocus(s.find);InvalidateRect(hwnd,null(),0);return;}},
        Cmd::FindNext|Cmd::ReplaceOne|Cmd::ReplaceAll=>{search_action(&mut *p,cmd);},
        Cmd::Left|Cmd::Center|Cmd::Right|Cmd::Justify=>{let mut f=pf();f.mask=8;f.alignment=match cmd{Cmd::Left=>1,Cmd::Center=>3,Cmd::Right=>2,_=>4};send(edit,EM_SETPARAFORMAT,0,&f as *const _ as isize);(*p).dirty=true;}
    }
    if (*p).book.is_some(){let s=&mut *p;layout(hwnd,s);if !s.gallery{sheets::focus(s);}sheets::repaint(hwnd,s);return;}
    if (*p).pdf.is_some(){let s=&mut *p;layout(hwnd,s);if !s.gallery{SetFocus(typing_place(s));}pdfs::repaint(hwnd,s);return;}
    if restyles(cmd)&&!(*p).pages.is_empty(){pages::restyled(&mut *p);(*p).outline_dirty=true;}else if !passive(cmd){(*p).pages.clear();(*p).outline_dirty=true;}layout(hwnd,&mut *p);if !(*p).preview&&!(*p).gallery&&!(*p).parts_panel&&!(*p).link_panel{SetFocus(edit);}count(&mut *p);InvalidateRect(hwnd,null(),0);
}}
fn things_in_table(s:&State)->bool{s.things.table}
unsafe fn keyboard_dropdown(hwnd:HWND,p:*mut State){unsafe{
 let choices=[Cmd::Font,Cmd::Size,Cmd::Color,Cmd::Effects,Cmd::Position,Cmd::List,Cmd::Spacing,Cmd::Indent,Cmd::PageSetup,Cmd::ZoomMenu];
 if let Some(i)=dropdown::simple(hwnd,&["Font family","Font size","Text colour","Highlight","Text position","List style","Paragraph spacing","Indents","Page setup","Zoom"],None,None){
  command(hwnd,p,choices[i]);
 }
}}
unsafe extern "system" fn rich_proc(edit:HWND,msg:u32,wp:WPARAM,lp:LPARAM,_:usize,parent:usize)->LRESULT{unsafe{
    let hwnd=parent as HWND;let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;
    if msg==WM_MOUSEWHEEL{SendMessageW(hwnd,msg,wp,lp);return 0;}
    // Between its objects a slide has no text to write into.
    if !p.is_null()&&IsWindow(hwnd)!=0&&(*p).edit==edit&&(*p).deck.is_some(){if matches!(msg,WM_CUT|WM_CLEAR|0x10d..=0x10f|0x286){return 0;}if matches!(msg,WM_KEYDOWN|WM_CHAR)&&slides::key(hwnd,p,msg,wp){return 0;}}
    if !p.is_null()&&IsWindow(hwnd)!=0&&(*p).edit==edit{
        let main=|lp:LPARAM|{let mut q=POINT{x:lp as i16 as i32,y:(lp>>16) as i16 as i32};MapWindowPoints(edit,hwnd,&mut q,1);q};
        match msg{
            WM_LBUTTONDBLCLK if (*p).painter.is_none()&&hf::double(hwnd,p,lp as i16 as i32,(lp>>16) as i16 as i32)=>return 0,
            WM_KEYDOWN if wp==VK_ESCAPE as usize&&(*p).inner.is_some()&&(*p).painter.is_none()&&(*p).things.pick.is_none()=>{hf::leave(hwnd,p);return 0;}
            WM_LBUTTONDOWN|WM_LBUTTONDBLCLK if (*p).painter.is_none()=>{hf::beside(hwnd,p,lp as i16 as i32,(lp>>16) as i16 as i32);let q=main(lp);if things::press(hwnd,p,q.x,q.y)||fields::click(hwnd,p,lp as i16 as i32,(lp>>16) as i16 as i32){return 0;}},
            WM_RBUTTONDOWN=>return 0,WM_RBUTTONUP=>{let q=main(lp);things::menu(hwnd,p,q.x,q.y);return 0;},
            WM_CONTEXTMENU=>{let q=pages::at(edit,selection(edit).min);let mut q=POINT{x:q.x,y:q.y};MapWindowPoints(edit,hwnd,&mut q,1);things::menu(hwnd,p,q.x+4,q.y+4);return 0;},
            WM_SETCURSOR=>{let mut q:POINT=std::mem::zeroed();GetCursorPos(&mut q);ScreenToClient(hwnd,&mut q);if let Some(c)=things::cursor(hwnd,&*p,q.x,q.y){SetCursor(LoadCursorW(null_mut(),c));return 1;}},
            WM_KEYDOWN|WM_CHAR if (*p).painter.is_none()&&(GetKeyState(VK_CONTROL as i32)>=0||matches!(wp as u16,VK_LEFT|VK_RIGHT|VK_UP|VK_DOWN))&&things::key(hwnd,p,msg,wp)=>return 0,
            _=>{}
        }
    }
    if msg==WM_PASTE{if !p.is_null(){extras::paste(&mut *p);pages::sync(hwnd,&mut *p,true);}return 0;}
    if matches!(msg,WM_CHAR)&&matches!(wp,10|20|23){return 0;}
    if msg==WM_KEYDOWN&&!p.is_null()&&wp==VK_ESCAPE as usize&&(*p).painter.take().is_some(){(*p).status.clear();InvalidateRect(hwnd,null(),0);return 0;}
    if msg==WM_KEYDOWN&&!p.is_null()&&wp==VK_F3 as usize{command(hwnd,p,if GetKeyState(VK_SHIFT as i32)<0{Cmd::Case}else{Cmd::FindNext});return 0;}
    if msg==WM_KEYDOWN&&!p.is_null()&&wp==VK_F9 as usize{let n=fields::recalc(&mut *p);(*p).status=if n==0{"All formulas are up to date.".into()}else{format!("{n} formula result{} updated.",if n==1{""}else{"s"})};InvalidateRect(hwnd,null(),0);return 0;}
    if msg==WM_KEYDOWN&&!p.is_null()&&wp==VK_F11 as usize{command(hwnd,p,Cmd::FullScreen);return 0;}
    if msg==WM_KEYDOWN&&!p.is_null()&&wp==VK_F4 as usize{keyboard_dropdown(hwnd,p);return 0;}
    if msg==WM_KEYDOWN&&!p.is_null()&&GetKeyState(VK_CONTROL as i32)<0{
        let key=wp as u16;let cmd=match key{80=>Some(Cmd::Print),83=>Some(if GetKeyState(VK_SHIFT as i32)<0{Cmd::SaveAs}else{Cmd::Save}),78|84=>Some(Cmd::New),13=>Some(Cmd::PageBreak),87=>{tabs::close(hwnd);return 0;},9=>{tabs::step(hwnd,if GetKeyState(VK_SHIFT as i32)<0{-1}else{1});return 0;},49..=57=>{let g=tabs::group(hwnd);if let Some(h)=g.get(if key==57{g.len()-1}else{key as usize-49}).copied(){tabs::activate(h);}return 0;},79=>Some(Cmd::Open),66=>Some(Cmd::Bold),73=>Some(Cmd::Italic),85=>Some(Cmd::Underline),90=>Some(Cmd::Undo),89=>Some(Cmd::Redo),70|72=>Some(Cmd::Find),69 if GetKeyState(VK_SHIFT as i32)<0=>Some(Cmd::Track),75=>Some(Cmd::Link),71=>Some(Cmd::GoTo),67|45=>Some(Cmd::Copy),88=>Some(Cmd::Cut),_=>None};if let Some(cmd)=cmd{command(hwnd,p,cmd);return 0;}
        if key==86{extras::paste(&mut *p);pages::sync(hwnd,&mut *p,true);return 0;}
    }let result=DefSubclassProc(edit,msg,wp,lp);if !p.is_null()&&IsWindow(hwnd)!=0&&(*p).edit==edit&&!(*p).loading{if msg==WM_CHAR{words::typed(&mut *p,wp as u16);}else if msg==WM_LBUTTONUP&&(*p).painter.is_none(){words::tick(&mut *p,lp);}}if msg==WM_LBUTTONUP&&!p.is_null()&&(*p).painter.is_some(){review::paint(&mut *p);}if !p.is_null()&&IsWindow(hwnd)!=0&&(*p).view.changing==0&&(matches!(msg,WM_KEYDOWN|WM_CHAR|WM_LBUTTONDOWN|WM_LBUTTONUP|WM_LBUTTONDBLCLK|WM_CUT|WM_CLEAR|WM_UNDO|0x10f)||msg==WM_MOUSEMOVE&&wp&1!=0){pages::sync(hwnd,&mut *p,!matches!(msg,WM_LBUTTONDOWN|WM_LBUTTONUP|WM_MOUSEMOVE));InvalidateRect(hwnd,null(),0);}result
}}
unsafe extern "system" fn proc(hwnd:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{unsafe{
    let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;
    match msg{
        WM_NCCREATE=>{let cs=&*(lp as *const CREATESTRUCTW);SetWindowLongPtrW(hwnd,GWLP_USERDATA,cs.lpCreateParams as isize);DefWindowProcW(hwnd,msg,wp,lp)},
        WM_CREATE if !p.is_null()=>{
            let s=&mut *p;let _=style_window(hwnd,s.dark);s.name=tabs::free_name();tabs::register(hwnd);
            s.host=pages::host(hwnd);if s.host.is_null(){return -1;}
            s.edit=crate::text_control::create(s.host,WS_CHILD|WS_VISIBLE|WS_TABSTOP,2);crate::text_control::attach(s.edit,pages::service());
            if s.edit.is_null(){return -1;}let font=cached_font(13*GetDpiForWindow(hwnd).max(96) as i32/96,400);s.file_menu.search=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_CHILD|WS_TABSTOP|ES_AUTOHSCROLL as u32,0,0,100,25,hwnd,9usize as HMENU,GetModuleHandleW(null()),null());send(s.file_menu.search,WM_SETFONT,font as usize,1);send(s.file_menu.search,0x00c5,255,0);SetWindowSubclass(s.file_menu.search,Some(cue_proc),7,0);SetWindowSubclass(s.file_menu.search,Some(file_menu::search_proc),2,hwnd as usize);for (i,slot) in [&mut s.find,&mut s.replace].into_iter().enumerate(){*slot=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_CHILD|WS_TABSTOP|ES_AUTOHSCROLL as u32,0,0,100,25,hwnd,(3+i) as HMENU,GetModuleHandleW(null()),null());send(*slot,WM_SETFONT,font as usize,1);send(*slot,0x00c5,255,0);}for (i,slot) in [&mut s.header_input,&mut s.footer_input].into_iter().enumerate(){*slot=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_CHILD|WS_TABSTOP|ES_AUTOHSCROLL as u32,0,0,100,25,hwnd,(6+i) as HMENU,GetModuleHandleW(null()),null());send(*slot,WM_SETFONT,font as usize,1);send(*slot,0x00c5,200,0);}s.outline_filter=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_CHILD|WS_TABSTOP|ES_AUTOHSCROLL as u32,0,0,100,25,hwnd,8usize as HMENU,GetModuleHandleW(null()),null());send(s.outline_filter,WM_SETFONT,font as usize,1);send(s.outline_filter,0x00c5,255,0);SetWindowSubclass(s.outline_filter,Some(cue_proc),7,1);s.template_search=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_CHILD|WS_TABSTOP|ES_AUTOHSCROLL as u32,0,0,100,25,hwnd,5usize as HMENU,GetModuleHandleW(null()),null());send(s.template_search,WM_SETFONT,font as usize,1);send(s.template_search,0x00c5,255,0);SetWindowSubclass(s.template_search,Some(cue_proc),7,2);SetWindowSubclass(s.edit,Some(rich_proc),1,hwnd as usize);send(s.edit,EM_EXLIMITTEXT,0,MAX_TEXT as isize);send(s.edit,EM_SETUNDOLIMIT,100,0);send(s.edit,EM_SETBKGNDCOLOR,0,rgb(WHITE) as isize);send(s.edit,EM_SETEVENTMASK,0,0x80001);
            if let Some(path)=s.initial.take(){match open_input(s,&path){std::result::Result::Ok(())=>record(s.owner,&path),Err(e)=>{blank(s);s.status=format!("Open failed: {e}");}}}else{blank(s);}
            layout(hwnd,s);SetTimer(hwnd,42,30000,None);SetFocus(typing_place(s));0
        },
        WM_NCHITTEST if !p.is_null()=>{let mut pt=POINT{x:lp as i16 as i32,y:(lp>>16) as i16 as i32};ScreenToClient(hwnd,&mut pt);let mut r:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut r);let dpi=GetDpiForWindow(hwnd).max(96) as i32;let e=8*dpi/96;
            let _=(r,e);if frame::passes(hwnd,lp){return HTTRANSPARENT as isize;}
            if pt.y<tabs::STRIP*dpi/96&&!(*p).hits.iter().any(|(r,_)|pt.x>=r.left&&pt.x<r.right&&pt.y>=r.top&&pt.y<r.bottom){if frame::framed(hwnd){HTTRANSPARENT as isize}else{HTCAPTION as isize}}else{HTCLIENT as isize}},
        WM_SIZE if !p.is_null()=>{if !(*p).edit.is_null(){layout(hwnd,&mut *p);}InvalidateRect(hwnd,null(),0);0},
        WM_ERASEBKGND=>1,
        WM_PAINT=>{let mut ps:PAINTSTRUCT=std::mem::zeroed();let dc=BeginPaint(hwnd,&mut ps);if !p.is_null()&&!(*p).edit.is_null(){let mut r:RECT=std::mem::zeroed();GetClientRect(hwnd,&mut r);let (w,h)=(r.right.max(1),r.bottom.max(1));let dpi=GetDpiForWindow(hwnd).max(96) as i32;let mem=CreateCompatibleDC(dc);let bmp=CreateCompatibleBitmap(dc,w,h);if !mem.is_null()&&!bmp.is_null(){let old=SelectObject(mem,bmp);draw_editor(&Canvas{dc:mem,dpi},&mut *p,w*96/dpi,h*96/dpi);BitBlt(dc,0,0,w,h,mem,0,0,SRCCOPY);SelectObject(mem,old);}if !bmp.is_null(){DeleteObject(bmp);}if !mem.is_null(){DeleteDC(mem);}}EndPaint(hwnd,&ps);0},
        WM_KEYDOWN if !p.is_null()&&wp==VK_F11 as usize=>{command(hwnd,p,Cmd::FullScreen);0},
        WM_KEYDOWN if !p.is_null()&&wp==VK_F4 as usize&&!(*p).file_menu.open=>{keyboard_dropdown(hwnd,p);0},
        WM_KEYDOWN if !p.is_null()&&wp==VK_ESCAPE as usize&&(*p).file_menu.open=>{command(hwnd,p,Cmd::File);0},
        WM_CTLCOLOREDIT if !p.is_null()=>{let s=&*p;let t=theme(s.dark);let dc=wp as HDC;let bg=if lp as HWND==s.file_menu.search{blend(t.ribbon,t.ink,4)}else{t.ribbon};SetTextColor(dc,rgb(t.ink));SetBkColor(dc,rgb(bg));SetDCBrushColor(dc,rgb(bg));GetStockObject(DC_BRUSH) as isize},
        WM_COMMAND if !p.is_null()=>{if wp&0xffff==9&&(wp>>16)&0xffff==EN_CHANGE as usize{(*p).file_menu.offset=0;InvalidateRect(hwnd,null(),0);}if wp&0xffff==30&&(wp>>16)&0xffff==EN_CHANGE as usize{slides::noted(&mut *p);}if wp&0xffff==8&&(wp>>16)&0xffff==EN_CHANGE as usize{(*p).outline_page=0;InvalidateRect(hwnd,null(),0);}if wp&0xffff==5&&(wp>>16)&0xffff==EN_CHANGE as usize{(*p).template_page=0;InvalidateRect(hwnd,null(),0);}if wp&0xffff==2&&(wp>>16)&0xffff==EN_CHANGE as usize&&!(*p).loading{(*p).dirty=true;if crate::font_map::has((*p).edit as usize){if let std::result::Result::Ok(raw)=raw_units((*p).edit){crate::font_map::sync((*p).edit as usize,raw);}}if (*p).link_panel{(*p).link_panel=false;layout(hwnd,&mut *p);}if (*p).view.changing==0{pages::changed(hwnd,&mut *p);}(*p).outline_dirty=true;(*p).status.clear();count(&mut *p);InvalidateRect(hwnd,null(),0);}0},
        WM_NOTIFY if !p.is_null()=>{if !(*p).loading{InvalidateRect(hwnd,null(),0);}0},
        WM_MOUSEWHEEL if !p.is_null()&&!(*p).preview=>{let delta=(wp>>16) as i16 as i32;if let Some(d)=(*p).book.as_ref().filter(|_|pages::live(&*p)){SendMessageW(d.grid,msg,wp,lp);}else if let Some(d)=(*p).pdf.as_ref().filter(|_|pages::live(&*p)){SendMessageW(d.view,msg,wp,lp);}else if GetKeyState(VK_CONTROL as i32)<0{command(hwnd,p,if delta>0{Cmd::ZoomIn}else{Cmd::ZoomOut});}else if pages::live(&*p)&&slides::wheel(hwnd,&mut *p,delta,lp){}else if pages::live(&*p){let dpi=GetDpiForWindow(hwnd).max(96) as i32;let s=&mut *p;let to=s.view.scroll-delta*dpi/96;pages::scroll_to(hwnd,s,to);}0},
        WM_MOUSEWHEEL if !p.is_null()&&(*p).preview=>{let delta=(wp>>16) as i16 as i32;if GetKeyState(VK_CONTROL as i32)<0{command(hwnd,p,if delta>0{Cmd::ZoomIn}else{Cmd::ZoomOut});}else{let s=&mut *p;let(w,h,_)=logical_size(hwnd);let(_,ph,_)=preview_geometry(s,w,h);let view=(h-content_top(s)-42).max(40);let stride=ph+crate::flow_layout::GAP;let current=crate::flow_layout::scroll_for_page(s.page,ph)+s.preview_scroll;let offset=(current-delta/2).clamp(0,crate::flow_layout::scroll_max(s.pages.len(),ph,view));s.page=(offset/stride) as usize;s.preview_scroll=offset%stride;InvalidateRect(hwnd,null(),0);}0},
        WM_LBUTTONDOWN if !p.is_null()=>{let(w,h,dpi)=logical_size(hwnd);let (rx,ry)=(lp as i16 as i32,(lp>>16) as i16 as i32);let x=rx*96/dpi;let y=ry*96/dpi;if tabs::press(hwnd,&mut *p,x,y,w)||(*p).file_menu.open||(*p).apart()||slides::mouse(hwnd,p,msg,rx,ry){return 0;}if rulers::hit(&*p,w,h,x,y).is_none()&&!(*p).hits.iter().any(|(r,_)|rx>=r.left&&rx<r.right&&ry>=r.top&&ry<r.bottom)&&(pages::over_paper(hwnd,&*p,rx,ry)&&things::press(hwnd,p,rx,ry)||IsWindow(hwnd)!=0&&pages::press(hwnd,&mut *p,rx,ry)){return 0;}if let Some(side)=rulers::hit(&*p,w,h,x,y){(*p).margin_drag=Some(rulers::Drag{side,draft:here(&*p),at:0});SetCapture(hwnd);rulers::update(&mut *p,w,h,x,y);InvalidateRect(hwnd,null(),0);}0},
        WM_CAPTURECHANGED if !p.is_null()=>{slides::mouse(hwnd,p,msg,0,0);things::lost(hwnd,&mut *p);if (*p).margin_drag.take().is_some(){(*p).status="Margin change cancelled.".into();InvalidateRect(hwnd,null(),0);}0},
        WM_MOUSEMOVE if !p.is_null()=>{let x=lp as i16 as i32;let y=(lp>>16) as i16 as i32;let (w,h,dpi)=logical_size(hwnd);if (*p).tab_drag.is_some(){tabs::dragging(hwnd,&mut *p,x*96/dpi,y*96/dpi,w);return 0;}if slides::mouse(hwnd,p,msg,x,y){return 0;}if pages::drag(hwnd,&mut *p,y)||things::drag(hwnd,&mut *p,x,y){return 0;}let side=if let Some(d)=(*p).margin_drag{rulers::update(&mut *p,w,h,x*96/dpi,y*96/dpi);InvalidateRect(hwnd,null(),0);Some(d.side)}else if (*p).file_menu.open{None}else{rulers::hit(&*p,w,h,x*96/dpi,y*96/dpi)};if let Some(side)=side{SetCursor(LoadCursorW(null_mut(),if matches!(side,rulers::Side::Left|rulers::Side::Right){IDC_SIZEWE}else if matches!(side,rulers::Side::Top|rulers::Side::Bottom){IDC_SIZENS}else{IDC_ARROW}));return 0;}let hit=(*p).hits.iter().find(|(r,_)|x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom).map(|(_,c)|*c);if (*p).hover!=hit{(*p).hover=hit;InvalidateRect(hwnd,null(),0);}let paper=hit.is_none()&&pages::live(&*p)&&pages::over_paper(hwnd,&*p,x,y);SetCursor(LoadCursorW(null_mut(),if paper{things::cursor(hwnd,&*p,x,y).unwrap_or(IDC_IBEAM)}else{IDC_ARROW}));let mut t:TRACKMOUSEEVENT=std::mem::zeroed();t.cbSize=std::mem::size_of::<TRACKMOUSEEVENT>() as u32;t.dwFlags=TME_LEAVE;t.hwndTrack=hwnd;TrackMouseEvent(&mut t);0},
        0x02a3 if !p.is_null()=>{(*p).hover=None;InvalidateRect(hwnd,null(),0);0},
        WM_LBUTTONUP if !p.is_null()=>{let x=lp as i16 as i32;let y=(lp>>16) as i16 as i32;if tabs::drop(hwnd,&mut *p)||slides::mouse(hwnd,p,msg,x,y)||pages::release(&mut *p)||things::release(hwnd,&mut *p,x,y){return 0;}if (*p).margin_drag.is_some(){let(w,h,dpi)=logical_size(hwnd);rulers::update(&mut *p,w,h,x*96/dpi,y*96/dpi);if let Some(d)=(*p).margin_drag.take(){ReleaseCapture();if rulers::finish(&mut *p,&d,w,h,y*96/dpi){}else if d.draft!=here(&*p){set_here(&mut *p,d.draft);(*p).status="Page margin updated.".into();layout(hwnd,&mut *p);}else{(*p).status="Page margin unchanged.".into();}InvalidateRect(hwnd,null(),0);}return 0;}let c=(*p).hits.iter().find(|(r,_)|x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom).map(|(_,c)|*c);if let Some(c)=c{command(hwnd,p,c);}else if (*p).file_menu.open{let(w,h,dpi)=logical_size(hwnd);let(a,b,pw,ph)=file_menu::dimensions(w,h);let (lx,ly)=(x*96/dpi,y*96/dpi);if lx<a||lx>=a+pw||ly<b||ly>=b+ph{command(hwnd,p,Cmd::File);}}0},
        WM_TIMER if !p.is_null()&&wp==43=>{KillTimer(hwnd,43);let s=&mut *p;ensure_pages(s);pages::sync(hwnd,s,false);InvalidateRect(hwnd,null(),0);0},
        WM_TIMER if !p.is_null()&&wp==voice::TIMER=>{voice::tick(hwnd,&mut *p);0},
        WM_MBUTTONUP|WM_RBUTTONUP if !p.is_null()=>{let (x,y)=(lp as i16 as i32,(lp>>16) as i16 as i32);if msg==WM_RBUTTONUP&&slides::mouse(hwnd,p,msg,x,y){return 0;}let hit=(*p).hits.iter().find(|(r,_)|x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom).map(|v|v.1);if let Some(Cmd::TabPick(i)|Cmd::TabClose(i))=hit{if msg==WM_MBUTTONUP{if let Some(h)=tabs::group(hwnd).get(i).copied(){tabs::close(h);}}else{tabs::menu(hwnd,i);}}else if msg==WM_RBUTTONUP&&pages::live(&*p)&&pages::over_paper(hwnd,&*p,x,y){things::menu(hwnd,p,x,y);}0},
        0x8014 if !p.is_null()=>{if !things::typing(&*p){things::end_text(hwnd,&mut *p,true);}0},0x8015 if !p.is_null()=>{command(hwnd,p,Cmd::Obj(things::Ob::Data));0},0x8016 if !p.is_null()=>{command(hwnd,p,[Cmd::Picture,Cmd::Chart,Cmd::Table][wp.min(2)]);0},
        WM_MOUSEACTIVATE if !p.is_null()=>{take_focus(hwnd,&*p);MA_ACTIVATE as isize},
        WM_TIMER if !p.is_null()&&wp==42=>{if (*p).dirty&&!(*p).loading&&!(*p).encrypted{match recovery_dir().and_then(|dir|snapshot(&mut *p,&dir)){std::result::Result::Ok(())=>{(*p).status="Recovery copy updated.".into();},Err(e)=>{(*p).status=format!("Recovery unavailable: {e}");}}InvalidateRect(hwnd,null(),0);}0},
        WM_CLOSE if !p.is_null()=>{SendMessageW(GetParent(hwnd),WM_CLOSE,0,0);0},
        WM_DESTROY if !p.is_null()=>{voice::stop(hwnd);tabs::closed(hwnd);0},
        WM_NCDESTROY if !p.is_null()=>{KillTimer(hwnd,42);KillTimer(hwnd,43);crate::font_map::clear((*p).edit as usize);things::forget((*p).edit);let owner=(*p).owner;SetWindowLongPtrW(hwnd,GWLP_USERDATA,0);drop(Box::from_raw(p));let _=owner;DefWindowProcW(hwnd,msg,wp,lp)},
        _=>DefWindowProcW(hwnd,msg,wp,lp)
    }
}}
fn rich_loaded()->bool{static READY:std::sync::OnceLock<bool>=std::sync::OnceLock::new();*READY.get_or_init(||unsafe{!windows_sys::Win32::System::LibraryLoader::LoadLibraryW(wide("Msftedit.dll").as_ptr()).is_null()})}
/// Where the keyboard belongs: the text, or the cells of a workbook.
fn typing_place(s:&State)->HWND{sheets::keys(s).or_else(||pdfs::keys(s)).unwrap_or(s.edit)}
/// A click anywhere in one side of a split window makes that side the active one.
unsafe fn take_focus(hwnd:HWND,s:&State){unsafe{let before=tabs::current();tabs::used(hwnd);if IsChild(hwnd,GetFocus())==0{SetFocus(if let Some(e)=things::text_edit(s){e}else if pages::live(s){typing_place(s)}else{hwnd});}if before!=Some(hwnd){frame::caption(GetParent(hwnd));if frame::split(GetParent(hwnd)){tabs::refresh();}}}}
/// A document in a window: that of the start screen, or a new one.
unsafe fn create(owner:HWND,dark:bool,path:Option<PathBuf>,visible:bool)->HWND{unsafe{
    let f=if owner.is_null(){frame::new(None,dark)}else{GetParent(owner)};let h=create_in(f,owner,dark,path);if visible&&!h.is_null(){tabs::activate(h);}h
}}
unsafe fn create_in(parent:HWND,owner:HWND,dark:bool,path:Option<PathBuf>)->HWND{unsafe{
    if parent.is_null()||!rich_loaded(){return null_mut();}
    let instance=GetModuleHandleW(null());let class=wide("RustOfficeDocumentsWindow");
    let wc=WNDCLASSW{lpfnWndProc:Some(proc),hInstance:instance,hCursor:LoadCursorW(null_mut(),IDC_ARROW),lpszClassName:class.as_ptr(),..std::mem::zeroed()};RegisterClassW(&wc);
    let state=Box::into_raw(Box::new(State::new(owner,dark,path)));let mut r:RECT=std::mem::zeroed();GetClientRect(parent,&mut r);
    CreateWindowExW(0,class.as_ptr(),wide("Document").as_ptr(),WS_CHILD|WS_CLIPCHILDREN|WS_CLIPSIBLINGS,0,0,r.right.max(100),r.bottom.max(100),parent,null_mut(),instance,state as *const c_void)
}}
/// A template page for the start screen.
pub(super) fn sheet(c:&Canvas,x:i32,y:i32,w:i32,h:i32,template:Option<usize>,edge:u32){extras::sheet(c,x,y,w,h,template,edge);}
pub(super) use slides::{cover,DECKS,deck_name};pub(in crate::ui) use sheets::{BOOKS,cover as book_cover};pub(in crate::ui) use pdfs::{NEW as PDFS,cover as pdf_cover};pub(super) use crate::pptx_design::DESIGNS;
/// What the button beside the tabs offers.
pub(super) const FRESH:[&str;5]=["Document","Presentation","Spreadsheet","PDF","Open file\u{2026}"];
unsafe fn fresh(s:&mut State,kind:u8,n:usize)->io::Result<()>{unsafe{match kind{1=>slides::blank(s,n),2=>sheets::blank_book(s,n),3=>pdfs::fresh(s,n),_=>{blank(s);std::result::Result::Ok(())}}}}
/// The same choice on the start screen, below the button.
pub(super) unsafe fn ask_fresh(owner:HWND,dark:bool,below:RECT)->Option<usize>{unsafe{dropdown::plain(owner,&FRESH,dark,below)}}
/// What is in a tab.
pub(super) unsafe fn kind_of(h:HWND)->Module{unsafe{let p=tabs::state(h);if p.is_null(){Module::Documents}else if (*p).deck.is_some(){Module::Presentations}else if (*p).book.is_some(){Module::Spreadsheets}else if (*p).pdf.is_some(){Module::Pdf}else{Module::Documents}}}
pub(super) enum Start{Blank,/// Slides with one of the ready-made designs.
    Deck(usize),/// Cells, empty or with something ready-made.
    Sheet(usize),/// A PDF: empty, joined, or from pictures.
    Pdf(usize),File(PathBuf),Template(usize)}
/// Open something from the start screen: a tab in the last window, or the first window.
pub(super) unsafe fn launch(owner:HWND,dark:bool,what:Start)->io::Result<()>{unsafe{
    if let Start::File(path)=&what&&let Some(h)=tabs::find_open(path){tabs::activate(h);return std::result::Result::Ok(());}
    let known=tabs::home_last().or_else(tabs::current);let hwnd=match known{Some(h)=>h,None=>{let h=create(owner,dark,None,false);if h.is_null(){return Err(io::Error::other("Could not start the document editor."));}h}};
    let load=|s:&mut State|match &what{Start::Blank=>{blank(s);std::result::Result::Ok(())},Start::Deck(n)=>slides::blank(s,*n),Start::Sheet(n)=>sheets::blank_book(s,*n),Start::Pdf(n)=>pdfs::fresh(s,*n),Start::File(path)=>open_input(s,path),Start::Template(n)=>load_template(s,&crate::templates::build(*n).ok_or_else(||io::Error::other("Template not found"))?)};
    match tabs::in_tab(hwnd,matches!(what,Start::Blank|Start::Deck(_)|Start::Sheet(_)|Start::Pdf(_))&&known.is_some(),load){
        std::result::Result::Ok(h)=>{if let Start::File(path)=&what{record(owner,path);}tabs::activate(h);std::result::Result::Ok(())},
        Err(e)=>{if known.is_none(){DestroyWindow(hwnd);}Err(e)}
    }
}}
/// Documents in other windows, for the start screen; its own are in its tabs.
pub(super) fn open_documents()->Vec<(HWND,String,bool)>{let own=tabs::at_home();tabs::all().into_iter().filter(|h|!own.contains(h)).map(|h|unsafe{(h,tabs::title(h),(*tabs::state(h)).dirty)}).collect()}
pub(super) use tabs::{Part,sign_of,tint};pub(super) const STRIP:i32=tabs::STRIP;
/// The row of tabs above the start screen.
pub(super) unsafe fn home_row(c:&Canvas,hover:Option<Part>,w:i32,dark:bool,paper:u32,zoomed:bool)->Vec<(RECT,Part)>{unsafe{tabs::row(c,&tabs::at_home(),None,hover,w,&theme(dark),paper,zoomed)}}
/// A tab was clicked on the start screen.
pub(super) unsafe fn home_tab(n:usize){unsafe{if let Some(h)=tabs::at_home().get(n){tabs::activate(*h);}}}
pub(super) unsafe fn home_close(n:usize){unsafe{if let Some(h)=tabs::at_home().get(n){tabs::close(*h);}}}
/// Back to the document used last. False when there is none.
pub(super) unsafe fn home_back()->bool{unsafe{match tabs::home_last(){Some(h)=>{tabs::activate(h);true},None=>false}}}
#[cfg(test)]pub(super) unsafe fn shown()->Option<(HWND,usize)>{unsafe{tabs::all().into_iter().find(|h|frame::on(*h)).map(|h|(h,tabs::group(h).len()))}}
#[cfg(test)]pub(super) fn answer(v:&[usize]){dropdown::CHOICES.with(|c|*c.borrow_mut()=if v.is_empty(){None}else{Some(v.iter().copied().collect())});}
#[cfg(test)]pub(super) unsafe fn go_home(h:HWND){unsafe{command(h,tabs::state(h),Cmd::Home);}}
pub(super) fn home_count()->usize{tabs::at_home().len()}
pub(super) unsafe fn bring(hwnd:HWND){unsafe{if tabs::all().contains(&hwnd){tabs::activate(hwnd);}}}
pub(super) fn shown_count()->usize{tabs::all().len()}
/// Whatever was used last comes to the front.
pub(super) unsafe fn front(owner:HWND){unsafe{let f=if frame::on(owner){GetParent(owner)}else{tabs::current().map_or(GetParent(owner),|h|GetParent(h))};if IsWindowEnabled(f)!=0{frame::front(f);}}}
#[cfg(test)]mod tests{
use super::*;

    #[test]fn semantic_heading_contents_and_navigation(){unsafe{
      let hwnd=create(null_mut(),false,None,false);let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
      let mut d=Document::from_text("Introduction\nBody of report\nMethods\nMethod text\nResults");d.paragraphs[0].heading=1;d.paragraphs[2].heading=2;d.paragraphs[4].heading=1;d.paragraphs[4].page_break_before=true;
      load_document(edit,&d).unwrap();let headings=outline_entries(edit).unwrap();println!("{headings:?}");assert_eq!(headings.iter().map(|h|h.level).collect::<Vec<_>>(),vec![1,2,1]);let snap=extract(edit).unwrap();assert_eq!(snap.paragraphs.iter().map(|q|q.heading).collect::<Vec<_>>(),vec![1,0,2,0,1]);
      select_range(edit,28,28);apply_heading(edit,4);assert_eq!(outline_entries(edit).unwrap()[1].level,3);apply_heading(edit,3);assert_eq!(outline_entries(edit).unwrap()[1].level,2);let snap=extract(edit).unwrap();let path=std::env::temp_dir().join(format!("office-headings-{}.docx",std::process::id()));docx::atomic_write(&path,&docx::encode_docx(&snap).unwrap()).unwrap();assert_eq!(docx::read_docx(&path).unwrap(),snap);fs::remove_file(path).unwrap();
      assert_eq!(insert_contents(edit,d.setup).unwrap(),3);let contents=extract(edit).unwrap();println!("{}",contents.plain());assert!(contents.plain().starts_with("Contents\n"));assert_eq!(outline_entries(edit).unwrap().len(),3);(*p).outline_entries=outline_entries(edit).unwrap();command(hwnd,p,Cmd::OutlineJump(1));assert_eq!(selection(edit).min,(&(*p).outline_entries)[1].start);assert!(contents.plain().contains("Results"));assert_eq!(insert_contents(edit,d.setup).unwrap(),3);assert_eq!(extract(edit).unwrap(),contents,"made again in its place");
      if let Some(out)=std::env::var_os("OFFICE_CONTENTS_FIXTURE"){docx::atomic_write(Path::new(&out),&docx::encode_docx(&contents).unwrap()).unwrap();}
      (*p).dirty=false;DestroyWindow(hwnd);
    }}
    #[test]fn header_footer_fields_and_rendering(){unsafe{
      let hwnd=create(null_mut(),false,None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
      let mut d=Document::from_text("First page body\nSecond page body");d.paragraphs[1].page_break_before=true;
      load_document(edit,&d).unwrap();
      command(hwnd,p,Cmd::PageParts);assert!((*p).parts_panel);SetWindowTextW((*p).header_input,wide("CEBEN-B | Project report").as_ptr());SetWindowTextW((*p).footer_input,wide("Confidential").as_ptr());(*p).draft_numbering=Numbering::PageOfTotal;(*p).draft_header_align=PartAlign::Left;(*p).draft_footer_align=PartAlign::Right;
      command(hwnd,p,Cmd::PartsApply);assert!(!(*p).preview&&!(*p).parts_panel&&(*p).dirty);
      d=extract(edit).unwrap();d.setup=(*p).setup;d.setup.border=true;(*p).setup.border=true;d.parts=(*p).parts.clone();assert_eq!(d.parts.footer_label(2,2),"Confidential  |  Page 2 of 2");
      let doc=std::env::temp_dir().join(format!("office-parts-{}.docx",std::process::id()));docx::atomic_write(&doc,&docx::encode_docx(&d).unwrap()).unwrap();let read=docx::read_docx(&doc).unwrap();assert_eq!(read,d);let recovery=std::env::temp_dir();snapshot(&mut *p,&recovery).unwrap();let rec=docx::read_docx((*p).recovery.as_ref().unwrap()).unwrap();assert_eq!(rec,d);clear_snapshot(&mut *p);
      let screen=GetDC(null_mut());let ranges=complete_pages(edit,screen,d.setup).unwrap();assert_eq!(ranges.len(),2);
      let a=rendered_page(edit,screen,d.setup,&ranges[..1],&d.parts,1,2).unwrap();let b=rendered_page(edit,screen,d.setup,&ranges[1..2],&d.parts,2,2).unwrap();ReleaseDC(null_mut(),screen);
      let stride=a.width as usize*4;let row=|img:&crate::pdf_export::PageImage,start:usize,end:usize|img.bgra[start*stride..end*stride].to_vec();let band=(a.height as usize*720/d.setup.height as usize).max(1);
      let border_x=(a.width as usize*180/d.setup.width as usize).max(1);let border_y=(a.height as usize*180/d.setup.height as usize).max(1);assert!((border_y.saturating_sub(2)..=border_y+2).any(|y|(border_x.saturating_sub(2)..=border_x+3).any(|x|a.bgra[y*stride+x*4]<200)));let header_a=row(&a,0,band);assert!(header_a.chunks_exact(4).any(|px|px[0]<200&&px[1]<200&&px[2]<200));assert_eq!(header_a,row(&b,0,band));
      let bottom=a.height as usize-band;let footer_a=row(&a,bottom,a.height as usize);assert!(footer_a.chunks_exact(4).any(|px|px[0]<200&&px[1]<200&&px[2]<200));assert_ne!(footer_a,row(&b,bottom,b.height as usize));
      let pdf=std::env::temp_dir().join(format!("office-parts-{}.pdf",std::process::id()));export_pdf(edit,d.setup,&d.parts,&pdf).unwrap();assert!(String::from_utf8_lossy(&fs::read(&pdf).unwrap()).contains("/Count 2"));
      if let Some(out)=std::env::var_os("OFFICE_PARTS_FIXTURE"){fs::copy(&doc,out).unwrap();}if let Some(out)=std::env::var_os("OFFICE_PARTS_PDF"){fs::copy(&pdf,out).unwrap();}
      command(hwnd,p,Cmd::PageParts);SetWindowTextW((*p).header_input,wide("Discard draft").as_ptr());command(hwnd,p,Cmd::PartsCancel);assert_eq!((*p).parts.header,d.parts.header);load_template(&mut *p,&read).unwrap();assert_eq!((*p).parts,d.parts);blank(&mut *p);assert_eq!((*p).parts,PageParts::default());fs::remove_file(doc).unwrap();fs::remove_file(pdf).unwrap();(*p).dirty=false;DestroyWindow(hwnd);
    }}
    #[test]fn png_docx_native_roundtrip(){unsafe{
       let hwnd=create(null_mut(),false,None,false);let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
       let hex="89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d49444154789c63606060f80f0001040100e48d2a2b0000000049454e44ae426082";
       let png=(0..hex.len()).step_by(2).map(|i|u8::from_str_radix(&hex[i..i+2],16).unwrap()).collect();
       let mut img=docx::Image::new(png,5000).unwrap();img.width=1440;img.height=1440;
       load_document(edit,&Document::from_text("Before after")).unwrap();select_range(edit,7,7);insert_picture(edit,img).unwrap();
       select_range(edit,7,8);resize_picture(edit,4000,8000,50).unwrap();let resized=selected_picture(edit).unwrap().unwrap();assert_eq!((resized.width,resized.height),(2000,2000));send(edit,EM_UNDO,0,0);let d=extract(edit).unwrap();assert_eq!(d.plain(),"Before \u{fffc}after");let img=d.paragraphs[0].runs.iter().find_map(|r|r.style.image.as_ref()).unwrap();assert_eq!((img.width,img.height),(1440,1440));
       let path=std::env::temp_dir().join(format!("office-png-{}.docx",std::process::id()));docx::atomic_write(&path,&docx::encode_docx(&d).unwrap()).unwrap();
       let read=docx::read_docx(&path).unwrap();assert_eq!(read,d);let html=String::from_utf8(docx::to_html(&read)).unwrap();assert!(html.contains("data:image/png;base64,"));
       load_document(edit,&read).unwrap();let d2=extract(edit).unwrap();assert_eq!(d2.plain(),d.plain());assert_eq!(d2.paragraphs[0].runs.iter().filter(|r|r.style.image.is_some()).count(),1);
       if let Some(out)=std::env::var_os("OFFICE_PNG_FIXTURE"){fs::copy(&path,out).unwrap();}fs::remove_file(path).unwrap();(*p).dirty=false;DestroyWindow(hwnd);
    }}
    #[test]fn table_tools_native(){unsafe{
       let hwnd=create(null_mut(),false,None,false);let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
       let mut d=Document::from_text("Before\nAfter");d.tables.push(Table::blank(1,3,3,6000));for r in 0..3{for c in 0..3{d.tables[0].rows[r].cells[c].paragraphs=Document::from_text(&format!("r{r}c{c}")).paragraphs;}}
       d.tables[0].rows[1].cells[1].look=docx::CellLook{fill:Some(0xffcc00),edges:5,valign:1,down:0};load_document(edit,&d).unwrap();
       let look=|r:usize,c:usize|extract(edit).unwrap().tables[0].rows[r].cells[c].look;assert_eq!(look(1,1),d.tables[0].rows[1].cells[1].look,"colour, lines and alignment are read back");assert_eq!(look(0,0).fill,None);
       let cell=move |r:usize,c:usize|{let raw=raw_units(edit).unwrap();let mut row=raw.iter().enumerate().filter(|v|*v.1==65529).nth(r).unwrap().0+2;for _ in 0..c{row+=raw[row..].iter().position(|u|*u==7).unwrap()+1;}row as i32};
       let text=|d:&Document|d.tables[0].rows.iter().map(|r|r.cells.iter().map(|c|c.paragraphs.iter().map(|p|p.runs.iter().map(|r|r.text.as_str()).collect::<String>()).collect::<Vec<_>>().join("/")).collect::<Vec<_>>()).collect::<Vec<_>>();
       let handle=p;let go=move |r,c,g|{select_range(edit,cell(r,c),cell(r,c));command(hwnd,handle,Cmd::Grid(g));extract(edit).unwrap()};use grid_ui::Go;
       let t=go(1,0,Go::RowAbove);assert_eq!(text(&t)[2][0],"r1c0");assert_eq!(t.tables[0].rows.len(),4);command(hwnd,p,Cmd::Undo);assert_eq!(text(&extract(edit).unwrap()),text(&d),"one undo restores the table");
       let t=go(1,2,Go::ColLeft);assert_eq!(text(&t)[1],["r1c0","r1c1","","r1c2"]);assert_eq!(t.tables[0].rows[0].cells.iter().map(|c|c.width).sum::<i32>()/10,600);let t=go(0,2,Go::ColDelete);assert_eq!(text(&t),text(&d));let t=go(0,0,Go::RowBelow);assert_eq!(text(&t)[1],["","",""]);let t=go(1,0,Go::RowDelete);assert_eq!(text(&t),text(&d));
       // Merge a block of four cells, save, read, and split it again.
       let join=|r,c,how|{select_range(edit,cell(r,c),cell(r,c));grid_ui::rebuild(&mut *handle,|t,a|{grid_ui::merge(t,a,how)?;std::result::Result::Ok((a.0,a.1))}).unwrap();};join(0,0,3);join(1,0,3);join(0,0,4);let t=extract(edit).unwrap();assert_eq!((t.tables[0].rows[0].cells.len(),t.tables[0].rows[1].cells.len(),t.tables[0].rows[2].cells.len()),(2,2,3),"{}",(*p).status);assert_eq!((t.tables[0].rows[0].cells[0].look.down,t.tables[0].rows[1].cells[0].look.down),(1,2));assert_eq!(text(&t)[0][0],"r0c0/r0c1/r1c0/r1c1");
       let bytes=docx::encode_docx(&t).unwrap();let path=std::env::temp_dir().join(format!("office-merge-{}.docx",std::process::id()));fs::write(&path,&bytes).unwrap();let back=docx::read_docx(&path).unwrap();fs::remove_file(&path).unwrap();assert_eq!(back.tables,t.tables);load_document(edit,&back).unwrap();assert_eq!(extract(edit).unwrap().tables,t.tables);
       (*p).pages.clear();ensure_pages(&mut *p);select_range(edit,cell(0,0),cell(0,0));grid_ui::rebuild(&mut *p,|t,a|{grid_ui::split(t,a.0,a.1,2)?;std::result::Result::Ok((0,0))}).unwrap();let t=extract(edit).unwrap();assert_eq!((t.tables[0].rows[0].cells[0].look.down,t.tables[0].rows[1].cells[0].look.down),(0,0));
       select_range(edit,cell(0,0),cell(0,0));pages::sync(hwnd,&mut *p,true);assert!((*p).things.table);go_delete(hwnd,p);assert!(extract(edit).unwrap().tables.is_empty());assert_eq!(extract(edit).unwrap().plain().trim(),"Before\nAfter");
       (*p).dirty=false;DestroyWindow(hwnd);
    }}
    unsafe fn go_delete(h:HWND,p:*mut State){unsafe{command(h,p,Cmd::Grid(grid_ui::Go::TableDelete));}}
    #[test]fn effects_and_indent_native_roundtrip(){unsafe{
      let hwnd=create(null_mut(),false,None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
      load_document(edit,&Document::from_text("H2O x2 text")).unwrap();
      select_range(edit,1,2);apply_effect(edit,6);select_range(edit,5,6);apply_effect(edit,5);select_range(edit,7,11);apply_effect(edit,0);
      select_range(edit,0,0);apply_indent(edit,0);apply_indent(edit,3);apply_indent(edit,4);
      let d=extract(edit).unwrap();let runs=&d.paragraphs[0].runs;
      assert!(runs.iter().any(|r|r.text=="2"&&r.style.script==Script::Sub));assert!(runs.iter().any(|r|r.text=="2"&&r.style.script==Script::Super));assert!(runs.iter().any(|r|r.text.contains("text")&&r.style.background==Some(0xffff00)));
      let sp=d.paragraphs[0].spacing;assert_eq!((sp.left,sp.right,sp.first),(360,360,-360));
      let path=std::env::temp_dir().join(format!("office-effects-{}.docx",std::process::id()));docx::atomic_write(&path,&docx::encode_docx(&d).unwrap()).unwrap();let read=docx::read_docx(&path).unwrap();assert_eq!(read,d);fs::remove_file(path).unwrap();
      load_document(edit,&read).unwrap();assert_eq!(extract(edit).unwrap(),d);
      (*p).dirty=false;DestroyWindow(hwnd);
    }}
    #[test]fn native_template_and_strike(){unsafe{
        let hwnd=create(null_mut(),false,None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;
        command(hwnd,p,Cmd::Templates);assert!((*p).gallery);command(hwnd,p,Cmd::TemplateCategory(4));assert_eq!((*p).template_category,4);
        let d=crate::templates::build(19).unwrap();load_template(&mut *p,&d).unwrap();assert!((*p).dirty&&!(*p).gallery&&(*p).path.is_none());
        let actual=extract((*p).edit).unwrap();assert_eq!(actual.tables.len(),1);assert_eq!(actual.tables[0].rows.len(),4);
        select_range((*p).edit,0,7);command(hwnd,p,Cmd::Strike);assert!(from_cf(&char_fmt((*p).edit)).strike);assert!(extract((*p).edit).unwrap().paragraphs[0].runs[0].style.strike);
        (*p).dirty=false;DestroyWindow(hwnd);
    }}
    #[test]fn rich_editor_roundtrip(){unsafe{
        let hwnd=create(null_mut(),false,None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;assert!(!edit.is_null());
        let d=Document{paragraphs:vec![Paragraph{slide:None,section:None,level:0,num:None,tabs:vec![],band:Default::default(),kin:0,align:Align::Center,runs:vec![Run{text:"Hello ".into(),style:Style{bold:true,size:32,..Style::default()}},Run{text:"தமிழ் 😀".into(),style:Style{italic:true,underline:true,..Style::default()}}],spacing:Spacing::default(),page_break_before:false,list:ListKind::None,heading:0,keep:0},Paragraph{slide:None,section:None,level:0,num:None,tabs:vec![],band:Default::default(),kin:0,align:Align::Right,runs:vec![Run{text:"Second".into(),style:Style::default()}],spacing:Spacing::default(),page_break_before:false,list:ListKind::None,heading:0,keep:0}],setup:PageSetup::default(),tables:vec![],parts:PageParts::default()};
        load_document(edit,&d).unwrap();let extracted=extract(edit).unwrap();assert_eq!(extracted.plain(),d.plain());assert_eq!(extracted.paragraphs[0].align,Align::Center);assert!(extracted.paragraphs[0].runs[0].style.bold);assert!(extracted.paragraphs[0].runs.iter().any(|r|r.style.italic&&r.style.underline));assert_eq!(extracted.paragraphs[1].align,Align::Right);
        select_range(edit,0,5);command(hwnd,p,Cmd::Bold);assert_eq!(char_fmt(edit).effects&CFM_BOLD,0);command(hwnd,p,Cmd::Undo);assert_ne!(char_fmt(edit).effects&CFM_BOLD,0);command(hwnd,p,Cmd::Redo);assert_eq!(char_fmt(edit).effects&CFM_BOLD,0);command(hwnd,p,Cmd::Undo);let rtf=stream_out(edit).unwrap();assert!(rtf.starts_with(b"{\\rtf"));
        let path=std::env::temp_dir().join(format!("office-editor-{}.docx",std::process::id()));docx::atomic_write(&path,&docx::encode_docx(&extracted).unwrap()).unwrap();assert_eq!(docx::read_docx(&path).unwrap(),extracted);fs::remove_file(path).unwrap();
        (*p).dirty=false;DestroyWindow(hwnd);
    }}
}





#[cfg(test)]mod preview_tests{
use super::*;

    #[test]fn editor_layout_visual(){unsafe{
        let hwnd=create(null_mut(),std::env::var_os("OFFICE_DARK_PREVIEW").is_some(),None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;assert!(!p.is_null());
        let w: i32=std::env::var("OFFICE_EDITOR_WIDTH").ok().and_then(|s|s.parse().ok()).unwrap_or(1220);let h: i32=850;let dpi=GetDpiForWindow(hwnd).max(96) as i32;SetWindowPos(hwnd,null_mut(),0,0,w*dpi/96,h*dpi/96,SWP_NOMOVE|SWP_NOZORDER|SWP_NOACTIVATE);let mut bi:BITMAPINFO=std::mem::zeroed();bi.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;bi.bmiHeader.biWidth=w;bi.bmiHeader.biHeight=-h;bi.bmiHeader.biPlanes=1;bi.bmiHeader.biBitCount=32;bi.bmiHeader.biCompression=BI_RGB;
        let dc=CreateCompatibleDC(null_mut());let mut pixels:*mut c_void=null_mut();let bmp=CreateDIBSection(dc,&bi,DIB_RGB_COLORS,&mut pixels,null_mut(),0);assert!(!bmp.is_null());let old=SelectObject(dc,bmp);
        let sample=Document{paragraphs:vec![Paragraph{slide:None,section:None,level:0,num:None,tabs:vec![],band:Default::default(),kin:0,align:Align::Left,runs:vec![Run{text:"Project notes".into(),style:Style{bold:true,size:48,..Style::default()}}],spacing:Spacing::default(),page_break_before:false,list:ListKind::None,heading:0,keep:0},Paragraph::default(),Paragraph{slide:None,section:None,level:0,num:None,tabs:vec![],band:Default::default(),kin:0,align:Align::Left,runs:vec![Run{text:"A new space for ideas, reports and everyday work.".into(),style:Style::default()}],spacing:Spacing::default(),page_break_before:false,list:ListKind::None,heading:0,keep:0},Paragraph{slide:None,section:None,level:0,num:None,tabs:vec![],band:Default::default(),kin:0,align:Align::Left,runs:vec![Run{text:"This document demonstrates the first editable workspace.".into(),style:Style{italic:true,..Style::default()}}],spacing:Spacing::default(),page_break_before:false,list:ListKind::None,heading:0,keep:0}],setup:PageSetup::default(),tables:vec![],parts:PageParts::default()};
        let sample=if let Some(path)=std::env::var_os("OFFICE_VISUAL_TABLE"){docx::read_docx(Path::new(&path)).unwrap()}else{sample};let sample=if std::env::var_os("OFFICE_BLANK_PREVIEW").is_some(){Document::from_text("")}else{sample};if let Some(path)=std::env::var_os("OFFICE_EDITOR_SAMPLE"){docx::atomic_write(Path::new(&path),&docx::encode_docx(&sample).unwrap()).unwrap();}stream_in((*p).edit,&docx::to_rtf(&sample)).unwrap();(*p).setup=sample.setup;(*p).parts=sample.parts.clone();if std::env::var_os("OFFICE_WATERMARK_PREVIEW").is_some(){(*p).parts.watermark="CONFIDENTIAL".into();}if sample.paragraphs.iter().all(|p|p.runs.is_empty()){default_typing_font((*p).edit);}count(&mut *p);layout(hwnd,&mut *p);if let std::result::Result::Ok(tab)=std::env::var("OFFICE_RIBBON_TAB"){(*p).tab=tab.parse().unwrap_or(0);}if std::env::var_os("OFFICE_PAGE_PREVIEW").is_some(){(*p).preview=true;layout(hwnd,&mut *p);}if std::env::var_os("OFFICE_TEMPLATE_PREVIEW").is_some(){(*p).gallery=true;layout(hwnd,&mut *p);}if std::env::var_os("OFFICE_OUTLINE_PREVIEW").is_some(){(*p).outline=true;(*p).outline_dirty=true;layout(hwnd,&mut *p);}if std::env::var_os("OFFICE_STYLE_PREVIEW").is_some(){(*p).style_panel=true;(*p).outline=false;layout(hwnd,&mut *p);}if std::env::var_os("OFFICE_LINK_PREVIEW").is_some(){command(hwnd,p,Cmd::Link);SetWindowTextW((*p).find,wide("Project website").as_ptr());SetWindowTextW((*p).replace,wide("https://example.com").as_ptr());}if std::env::var_os("OFFICE_FILE_PREVIEW").is_some(){command(hwnd,p,Cmd::File);if let Some(dir)=std::env::var_os("OFFICE_FILE_FIXTURES"){let dir=PathBuf::from(dir);(*p).file_menu.recent=["Project plan.docx","Assessment draft.docx","Cover letter.docx","Meeting notes.docx"].iter().map(|n|dir.join(n)).collect();}}draw_editor(&Canvas{dc,dpi:96},&mut *p,w,h);
        assert!((*p).hits.iter().all(|(r,_)|r.left>=0&&r.right<=w&&r.top>=0&&r.bottom<=h));let x=paper_x(&*p,w,paper_width(&*p,w));
        if !(*p).preview&&!(*p).gallery&&!(*p).file_menu.open{let saved=SaveDC(dc);let _=x;let mut o=POINT{x:0,y:0};MapWindowPoints((*p).edit,hwnd,&mut o,1);IntersectClipRect(dc,0,content_top(&*p),w,h-STATUS);SetViewportOrgEx(dc,o.x,o.y,null_mut());SendMessageW((*p).edit,WM_PRINTCLIENT,dc as usize,(PRF_CLIENT|PRF_ERASEBKGND) as isize);RestoreDC(dc,saved);}if (*p).link_panel{for (i,e) in [(*p).find,(*p).replace].into_iter().enumerate(){let saved=SaveDC(dc);SetViewportOrgEx(dc,82+i as i32*300,171+PANEL_SHIFT,null_mut());SendMessageW(e,WM_PRINTCLIENT,dc as usize,(PRF_CLIENT|PRF_ERASEBKGND) as isize);RestoreDC(dc,saved);}}GdiFlush();
        if let Some(path)=std::env::var_os("OFFICE_EDITOR_PREVIEW"){
            let raw=std::slice::from_raw_parts(pixels as *const u8,(w*h*4) as usize);let mut b=Vec::new();b.extend_from_slice(b"BM");b.extend_from_slice(&(54u32+raw.len() as u32).to_le_bytes());b.extend_from_slice(&0u32.to_le_bytes());b.extend_from_slice(&54u32.to_le_bytes());b.extend_from_slice(&40u32.to_le_bytes());b.extend_from_slice(&w.to_le_bytes());b.extend_from_slice(&(-h).to_le_bytes());b.extend_from_slice(&1u16.to_le_bytes());b.extend_from_slice(&32u16.to_le_bytes());b.extend_from_slice(&[0;24]);b.extend_from_slice(raw);fs::write(path,b).unwrap();
        }
        SelectObject(dc,old);DeleteObject(bmp);DeleteDC(dc);(*p).dirty=false;DestroyWindow(hwnd);
    }}
}


#[cfg(test)]mod advanced_tests{
use super::*;

    #[test]fn page_measurement_spacing_and_search(){unsafe{
        assert_eq!(std::mem::size_of::<ParaFormat>(),188);
        let hwnd=create(null_mut(),false,None,false);assert!(!hwnd.is_null());
        let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let s=&mut *p;let edit=s.edit;
        let mut d=Document::from_text("Alpha alpha beta\nSecond".replace("\\n","\n").as_str());d.paragraphs[0].spacing=Spacing{before:120,after:240,line:360,..Spacing::default()};
        load_document(edit,&d).unwrap();let a=extract(edit).unwrap();assert_eq!(a.paragraphs[0].spacing,d.paragraphs[0].spacing);
        SetWindowTextW(s.find,wide("alpha").as_ptr());SetWindowTextW(s.replace,wide("omega").as_ptr());select_range(edit,0,0);
        search_action(s,Cmd::FindNext);let hit=selection(edit);assert_eq!((hit.min,hit.max),(0,5));search_action(s,Cmd::ReplaceAll);assert_eq!(String::from_utf16_lossy(&text_units(edit).unwrap()),"omega omega beta\rSecond".replace("\\r","\r"));
        let text=(0..160).map(|i|format!("Paragraph {i}: Actual page measurement for a longer document. Text wraps using page margins and selected paper size.")).collect::<Vec<_>>().join("\n");
        load_document(edit,&Document::from_text(&text)).unwrap();let dc=GetDC(null_mut());assert!(!dc.is_null());let pages=paginate(edit,dc,PageSetup::default());ReleaseDC(null_mut(),dc);
        assert!(pages.len()>1,"expected multiple pages, found {}",pages.len());assert_eq!(pages[0].min,0);assert_eq!(pages.last().unwrap().max,text_units(edit).unwrap().len() as i32);assert!(pages.windows(2).all(|w|w[0].max==w[1].min));
        s.preview=true;s.pages=pages;s.page=1;layout(hwnd,s);assert_eq!(IsWindowVisible(edit),0);
        s.dirty=false;DestroyWindow(hwnd);
    }}
}#[cfg(test)]mod table_tests{
use super::*;

    #[test]fn editable_tables_and_docx_roundtrip(){unsafe{
        let hwnd=create(null_mut(),false,None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
        let mut d=Document::from_text("Before\nAfter");let mut table=Table::blank(1,2,2,4000);
        table.rows[0].cells[0].paragraphs=Document::from_text("First\nSecond").paragraphs;
        table.rows[0].cells[1].paragraphs=Document::from_text("B").paragraphs;
        table.rows[1].cells[0].paragraphs=Document::from_text("C").paragraphs;
        table.rows[1].cells[1].paragraphs=Document::from_text("D").paragraphs;
        table.rows[0].cells[0].paragraphs[0].runs[0].style.bold=true;d.tables.push(table);
        load_document(edit,&d).unwrap();let actual=extract(edit).unwrap();
        assert_eq!(actual,d);
        let raw=raw_units(edit).unwrap();let first=raw.iter().position(|&u|u==65529).unwrap()+2;
        select_range(edit,first as i32,(first+5) as i32);send(edit,0xc2,1,wide("Edited").as_ptr() as isize);
        let changed=extract(edit).unwrap();assert_eq!(changed.tables[0].rows[0].cells[0].paragraphs[0].runs[0].text,"Edited");assert_eq!(changed.tables[0].rows[0].cells[1].paragraphs[0].runs[0].text,"B");
        let file=std::env::temp_dir().join(format!("office-table-{}.docx",std::process::id()));docx::atomic_write(&file,&docx::encode_docx(&changed).unwrap()).unwrap();assert_eq!(docx::read_docx(&file).unwrap(),changed);fs::remove_file(file).unwrap();
        if let Some(path)=std::env::var_os("OFFICE_TABLE_SAMPLE"){docx::atomic_write(Path::new(&path),&docx::encode_docx(&changed).unwrap()).unwrap();}
        let dc=GetDC(null_mut());let pages=paginate(edit,dc,PageSetup::default());ReleaseDC(null_mut(),dc);assert_eq!(pages.last().unwrap().max,raw_units(edit).unwrap().len() as i32);
        (*p).dirty=false;DestroyWindow(hwnd);
    }}
    #[test]fn insert_table_at_cursor(){unsafe{
        let hwnd=create(null_mut(),false,None,false);let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
        load_document(edit,&Document::from_text("Before\nAfter")).unwrap();select_range(edit,7,7);
        insert_table(edit,3,2,4800).unwrap();let d=extract(edit).unwrap();
        assert_eq!(d.tables.len(),1);assert_eq!(d.tables[0].rows.len(),3);assert!(d.tables[0].rows.iter().all(|r|r.cells.len()==2&&r.cells[0].width==2400));
        assert!(d.paragraphs.iter().any(|p|p.runs.iter().any(|r|r.text=="Before")));assert!(d.paragraphs.iter().any(|p|p.runs.iter().any(|r|r.text=="After")));(*p).dirty=false;DestroyWindow(hwnd);
    }}
}#[cfg(test)]mod break_tests{
use super::*;
#[test]fn paragraph_break_preview(){unsafe{
    let hwnd=create(null_mut(),false,None,false);let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
    let mut d=Document::from_text("First\nSecond");d.paragraphs[1].page_break_before=true;
    load_document(edit,&d).unwrap();assert!(extract(edit).unwrap().paragraphs[1].page_break_before);
    let dc=GetDC(null_mut());let pages=paginate(edit,dc,PageSetup::default());ReleaseDC(null_mut(),dc);
    assert_eq!(pages.len(),2);assert_eq!(pages[0].max,pages[1].min);let actual=extract(edit).unwrap();assert!(actual.paragraphs[1].page_break_before);let file=std::env::temp_dir().join(format!("office-break-{}.docx",std::process::id()));docx::atomic_write(&file,&docx::encode_docx(&actual).unwrap()).unwrap();assert!(docx::read_docx(&file).unwrap().paragraphs[1].page_break_before);fs::remove_file(file).unwrap();select_range(edit,6,6);command(hwnd,p,Cmd::PageBreak);assert!(!extract(edit).unwrap().paragraphs[1].page_break_before);
    (*p).dirty=false;DestroyWindow(hwnd);
}}}
#[cfg(test)]mod output_tests{
use super::*;

    #[test]fn pdf_and_recovery_roundtrip(){unsafe{
        let hwnd=create(null_mut(),false,None,false);let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
        let mut d=Document::from_text("First PDF page\nSecond PDF page");d.paragraphs[1].page_break_before=true;d.paragraphs[0].runs[0].style.bold=true;
        load_document(edit,&d).unwrap();
        let dir=std::env::temp_dir().join(format!("office-output-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();let file=dir.join("test.pdf");
        export_pdf(edit,d.setup,&d.parts,&file).unwrap();let bytes=fs::read(&file).unwrap();assert!(bytes.starts_with(b"%PDF-1.4"));assert!(String::from_utf8_lossy(&bytes).contains("/Count 2"));
        if let Some(path)=std::env::var_os("OFFICE_PDF_SAMPLE"){fs::copy(&file,path).unwrap();}
        (*p).dirty=true;snapshot(&mut *p,&dir).unwrap();let recovery=(*p).recovery.clone().unwrap();assert_eq!(docx::read_docx(&recovery).unwrap(),d);
        select_range(edit,0,5);send(edit,0xc2,1,wide("Changed").as_ptr() as isize);snapshot(&mut *p,&dir).unwrap();assert!(docx::read_docx(&recovery).unwrap().plain().starts_with("Changed"));
        clear_snapshot(&mut *p);assert!(!recovery.exists());fs::remove_file(file).unwrap();fs::remove_dir(dir).unwrap();(*p).dirty=false;DestroyWindow(hwnd);
    }}
    #[test]fn list_docx_and_native_roundtrip(){unsafe{
        let hwnd=create(null_mut(),false,None,false);let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
        let mut d=Document::from_text("Bullet\nNumber one\nNumber two");d.paragraphs[0].list=ListKind::Bullet;d.paragraphs[1].list=ListKind::Decimal;d.paragraphs[2].list=ListKind::Decimal;
        load_document(edit,&d).unwrap();let extracted=extract(edit).unwrap();assert_eq!(extracted,d);
        let file=std::env::temp_dir().join(format!("office-list-{}.docx",std::process::id()));docx::atomic_write(&file,&docx::encode_docx(&d).unwrap()).unwrap();assert_eq!(docx::read_docx(&file).unwrap(),d);fs::remove_file(file).unwrap();(*p).dirty=false;DestroyWindow(hwnd);
    }}
}
#[cfg(test)]
#[test]fn hyperlink_native_roundtrip(){unsafe{
 let hwnd=create(null_mut(),false,None,false);let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
 load_document(edit,&Document::from_text("Before label after")).unwrap();select_range(edit,7,12);command(hwnd,p,Cmd::Link);assert!((*p).link_panel);SetWindowTextW((*p).find,wide("Read more").as_ptr());SetWindowTextW((*p).replace,wide("https://example.com/?a=1&b=2").as_ptr());command(hwnd,p,Cmd::LinkApply);assert!(!(*p).link_panel&&(*p).dirty);
 let d=extract(edit).unwrap();println!("{d:?}");assert_eq!(d.plain(),"Before Read more https://example.com/?a=1&b=2 after");let r=d.paragraphs[0].runs.iter().find(|r|r.style.link.is_some()).unwrap();assert_eq!(r.text,"https://example.com/?a=1&b=2");assert_eq!(r.style.link.as_deref(),Some("https://example.com/?a=1&b=2"));
 let html=String::from_utf8(docx::to_html(&d)).unwrap();assert!(html.contains("href=\"https://example.com/?a=1&amp;b=2\""));assert!(!docx::valid_url("javascript:alert(1)"));assert!(!docx::valid_url("https://a/\""));assert!(!docx::valid_url("https://a@b/"));
 let path=std::env::temp_dir().join(format!("office-link-{}.docx",std::process::id()));docx::atomic_write(&path,&docx::encode_docx(&d).unwrap()).unwrap();let rd=docx::read_docx(&path).unwrap();assert_eq!(rd,d);stream_in(edit,&docx::to_rtf(&rd)).unwrap();assert_eq!(extract(edit).unwrap(),rd);assert_eq!(String::from_utf16_lossy(&text_units(edit).unwrap()),"Before Read more https://example.com/?a=1&b=2 after");fs::remove_file(path).unwrap();
 if let Some(out)=std::env::var_os("OFFICE_LINK_FIXTURE"){docx::atomic_write(Path::new(&out),&docx::encode_docx(&d).unwrap()).unwrap();}
 (*p).dirty=false;DestroyWindow(hwnd);
}}
#[cfg(test)]
#[test]fn ribbon_zoom_and_font(){unsafe{
 let hwnd=create(null_mut(),false,None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
 assert_eq!(from_cf(&char_fmt(edit)).size,24);assert_eq!(from_cf(&char_fmt(edit)).font,"Calibri");
 send(edit,0xc2,1,wide("Quarterly report").as_ptr() as isize);assert_eq!(extract(edit).unwrap().paragraphs[0].runs[0].style.size,24);
 let original=extract(edit).unwrap();let dc=GetDC(null_mut());let a=paginate(edit,dc,(*p).setup);let(mut n,mut d)=(0u32,0u32);send(edit,WM_USER+224,&mut n as *mut _ as usize,&mut d as *mut _ as isize);assert!(n>0&&d>0);let before=n as f64/d as f64;
 command(hwnd,p,Cmd::ZoomOut);send(edit,WM_USER+224,&mut n as *mut _ as usize,&mut d as *mut _ as isize);assert!((n as f64/d as f64)<before);assert_eq!(extract(edit).unwrap(),original);let b=paginate(edit,dc,(*p).setup);assert_eq!(a.iter().map(|r|(r.min,r.max)).collect::<Vec<_>>(),b.iter().map(|r|(r.min,r.max)).collect::<Vec<_>>());ReleaseDC(null_mut(),dc);
 let top=content_top(&*p);command(hwnd,p,Cmd::Ruler);assert!(content_top(&*p)<top);command(hwnd,p,Cmd::Ruler);assert_eq!(content_top(&*p),top);
 for i in 0..7{command(hwnd,p,Cmd::Tab(i));assert_eq!((*p).tab,i);}
 command(hwnd,p,Cmd::StylePick(2));assert_eq!(extract(edit).unwrap().paragraphs[0].heading,1);
 let dc=CreateCompatibleDC(null_mut());let screen=GetDC(null_mut());let bmp=CreateCompatibleBitmap(screen,1600,900);let prev=SelectObject(dc,bmp);ReleaseDC(null_mut(),screen);
 for dark in [false,true]{(*p).dark=dark;for w in [1120,1220,1600]{for tab in 0..7{(*p).tab=tab;draw_editor(&Canvas{dc,dpi:96},&mut *p,w,850);let hits=&(*p).hits;assert!(hits.iter().all(|(r,_)|r.left>=0&&r.right<=w&&r.top>=0&&r.bottom<=850));for (i,(a,_)) in hits.iter().enumerate(){for(b,_)in &hits[i+1..]{assert!(a.right<=b.left||b.right<=a.left||a.bottom<=b.top||b.bottom<=a.top,"overlapping controls at {w}, tab {tab}");}}}}}
 SelectObject(dc,prev);DeleteObject(bmp);DeleteDC(dc);(*p).dirty=false;DestroyWindow(hwnd);
}}
#[cfg(test)]
#[test]fn interactive_rulers_styles_and_page_navigation(){unsafe{
 let hwnd=create(null_mut(),false,None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
 let(w,h,dpi)=logical_size(hwnd);let initial=(*p).setup;let (x,_,pw,_)=pages::active_sheet(&*p,w,h);let mx=x+pw*initial.left/initial.width;let my=content_top(&*p)-20;
 assert_eq!(rulers::hit(&*p,w,h,mx,my),Some(rulers::Side::Left));
 let xy=|x:i32,y:i32|((x*dpi/96) as u16 as isize)|(((y*dpi/96) as u16 as isize)<<16);
 send(hwnd,WM_LBUTTONDOWN,0,xy(mx,my));assert!((*p).margin_drag.is_some());let nx=mx+pw*720/initial.width;
 send(hwnd,WM_MOUSEMOVE,0,xy(nx,my));assert_eq!((*p).setup,initial);assert!((*p).margin_drag.unwrap().draft.left>initial.left);
 send(hwnd,WM_LBUTTONUP,0,xy(nx,my));assert!((*p).margin_drag.is_none());assert_eq!((*p).setup.left,2160);assert!((*p).dirty);
 let q=rulers::adjusted((*p).setup,&(*p).parts,rulers::Side::Right,100000);assert!(q.valid());assert!(q.right<=5760);
 let mut parts=(*p).parts.clone();parts.header="Header".into();assert_eq!(rulers::adjusted((*p).setup,&parts,rulers::Side::Top,0).top,720);
 let mut doc=Document::from_text("First page\nSecond page\nThird page");doc.paragraphs[1].page_break_before=true;doc.paragraphs[2].page_break_before=true;load_document(edit,&doc).unwrap();(*p).pages.clear();select_range(edit,0,0);ensure_pages(&mut *p);assert_eq!((*p).pages.len(),3);
 command(hwnd,p,Cmd::NextPage);assert_eq!(caret_page(&*p),1);command(hwnd,p,Cmd::Preview);assert!((*p).preview);assert_eq!((*p).page,1);command(hwnd,p,Cmd::NextPage);assert_eq!((*p).page,2);command(hwnd,p,Cmd::Preview);assert!(!(*p).preview);ensure_pages(&mut *p);assert_eq!(caret_page(&*p),2);
 (*p).preview=true;(*p).preview_zoom=0;(*p).preview_scroll=0;let(pw,ph,_)=preview_geometry(&*p,w,h);let x=paper_x(&*p,w,pw);let view=(h-content_top(&*p)-42).max(40);let at=crate::flow_layout::scroll_for_page((*p).page,ph);let actual_scroll=at.clamp(0,crate::flow_layout::scroll_max((*p).pages.len(),ph,view));let y=content_top(&*p)+4+at-actual_scroll+ph*(*p).setup.top/(*p).setup.height;
 assert_eq!(rulers::hit(&*p,w,h,x-18,y),Some(rulers::Side::Top));let old_top=(*p).setup.top;send(hwnd,WM_LBUTTONDOWN,0,xy(x-18,y));assert!((*p).margin_drag.is_some());send(hwnd,WM_MOUSEMOVE,0,xy(x-18,y+ph*720/(*p).setup.height));send(hwnd,WM_LBUTTONUP,0,xy(x-18,y+ph*720/(*p).setup.height));assert_eq!((*p).setup.top,old_top+720);let mut d=extract(edit).unwrap();d.setup=(*p).setup;let margin_file=std::env::temp_dir().join(format!("office-margin-{}.docx",std::process::id()));docx::atomic_write(&margin_file,&docx::encode_docx(&d).unwrap()).unwrap();assert_eq!(docx::read_docx(&margin_file).unwrap().setup,d.setup);fs::remove_file(margin_file).unwrap();
 (*p).preview=false;layout(hwnd,&mut *p);select_range(edit,0,0);let saved=presets::capture(edit).unwrap();let mut custom=saved.clone();custom.font="Georgia".into();custom.size=40;custom.bold=true;custom.color=0x225588;custom.align=3;custom.before=120;custom.after=240;custom.line=360;assert!((*p).presets.update(2,Some(custom)));
 command(hwnd,p,Cmd::StylePanel);assert!((*p).style_panel&&!(*p).outline);command(hwnd,p,Cmd::StylePick(2));let a=extract(edit).unwrap();assert_eq!(a.paragraphs[0].heading,1);assert_eq!(a.paragraphs[0].runs[0].style.font,"Georgia");assert_eq!(a.paragraphs[0].runs[0].style.size,40);assert_eq!(a.paragraphs[0].runs[0].style.color,0x225588);assert_eq!(a.paragraphs[0].align,Align::Center);
 let dc=CreateCompatibleDC(null_mut());let screen=GetDC(null_mut());let bmp=CreateCompatibleBitmap(screen,1220,850);let old=SelectObject(dc,bmp);ReleaseDC(null_mut(),screen);for dark in [false,true]{(*p).dark=dark;for (w,h) in [(1120,600),(1220,850)]{draw_editor(&Canvas{dc,dpi:96},&mut *p,w,h);let hits=&(*p).hits;assert!(hits.iter().all(|(r,_)|r.left>=0&&r.right<=w&&r.top>=0&&r.bottom<=h));for (i,(a,_)) in hits.iter().enumerate(){for(b,_)in &hits[i+1..]{assert!(a.right<=b.left||b.right<=a.left||a.bottom<=b.top||b.bottom<=a.top,"style panel overlap {w}x{h}");}}}}SelectObject(dc,old);DeleteObject(bmp);DeleteDC(dc);command(hwnd,p,Cmd::Outline);assert!((*p).outline&&!(*p).style_panel);
 (*p).dirty=false;DestroyWindow(hwnd);
}}



#[cfg(test)]
mod layout_acceptance{
 use super::*;
 #[test]fn native_reflow_after_edit_and_geometry(){unsafe{
  let hwnd=create(null_mut(),true,None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA)as *mut State;let s=&mut *p;let edit=s.edit;
  let body=(0..110).map(|i|format!("Paragraph {i}: Tamil தமிழ், Arabic العربية, emoji 😀, mixed logical text.")).collect::<Vec<_>>().join("\n");
  load_document(edit,&Document::from_text(&body)).unwrap();
  let dc=GetDC(null_mut());assert!(!dc.is_null());select_range(edit,7,19);let before=selection(edit);let a=paginate(edit,dc,s.setup);assert!(a.len()>1);assert_eq!(a.last().unwrap().max,raw_units(edit).unwrap().len()as i32);assert_eq!((selection(edit).min,selection(edit).max),(before.min,before.max));
  let mut narrow=s.setup;narrow.left+=720;narrow.right+=720;
  let b=paginate(edit,dc,narrow);assert!(b.len()>=a.len());assert_eq!(b.last().unwrap().max,a.last().unwrap().max);
  let len=raw_units(edit).unwrap().len()as i32;select_range(edit,0,len);send(edit,0xc2,1,wide("Short தமிழ் العربية 😀").as_ptr()as isize);let c=paginate(edit,dc,s.setup);assert_eq!(c.len(),1);assert_eq!(c[0].max,raw_units(edit).unwrap().len()as i32);
  ReleaseDC(null_mut(),dc);s.dirty=false;DestroyWindow(hwnd);
 }}
 #[test]fn native_preview_continuous_scroll(){unsafe{
  let hwnd=create(null_mut(),true,None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;
  let s=&mut *p;let mut d=Document::from_text("Page one\nPage two\nPage three");d.paragraphs[1].page_break_before=true;d.paragraphs[2].page_break_before=true;load_document(s.edit,&d).unwrap();s.pages.clear();ensure_pages(s);assert_eq!(s.pages.len(),3);
  s.preview=true;s.preview_zoom=50;s.page=0;s.preview_scroll=0;let(w,h)=(1220,850+PANEL_SHIFT);let dc=CreateCompatibleDC(null_mut());let screen=GetDC(null_mut());let bmp=CreateCompatibleBitmap(screen,w,h);ReleaseDC(null_mut(),screen);let old=SelectObject(dc,bmp);let c=Canvas{dc,dpi:96};draw_editor(&c,s,w,h);
  let(pw,ph,_)=preview_geometry(s,w,h);let x=paper_x(s,w,pw)+pw-10;let y=content_top(s)+4+ph+crate::flow_layout::GAP+5;assert!(y<h-34);assert_eq!(GetPixel(dc,x,y),rgb(WHITE),"second page visible in same canvas");
  let before=selection(s.edit);for _ in 0..12{SendMessageW(hwnd,WM_MOUSEWHEEL,((-120i16 as u16)as usize)<<16,0);}assert!(s.page>=1);let after=selection(s.edit);assert_eq!((before.min,before.max),(after.min,after.max));SelectObject(dc,old);DeleteObject(bmp);DeleteDC(dc);s.dirty=false;DestroyWindow(hwnd);
 }}
 #[test]fn external_word_wps_fixtures(){unsafe{
  let Some(root)=std::env::var_os("OFFICE_LAYOUT_FIXTURES")else{eprintln!("external Word/WPS fixture gate not run (set OFFICE_LAYOUT_FIXTURES)");return;};
  for name in ["word-roundtrip.docx","wps-roundtrip.docx"]{
   let path=PathBuf::from(&root).join(name);let d=docx::read_docx(&path).unwrap_or_else(|e|panic!("{name}: import failed: {e}"));
   let encoded=docx::encode_docx(&d).unwrap();let decoded=docx::read_docx_reader(io::Cursor::new(encoded)).unwrap();assert_eq!(d,decoded,"{name}: model serialization changed");
   let hwnd=create(null_mut(),true,None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA)as *mut State;let s=&mut *p;
   load_document(s.edit,&d).unwrap();let native=extract(s.edit).unwrap();
   assert_eq!(native.plain(),d.plain(),"{name}: native plain text changed");assert_eq!(native.tables.len(),d.tables.len(),"{name}: table count changed");
   let cells=|doc:&Document|doc.tables.iter().flat_map(|t|t.rows.iter()).flat_map(|r|r.cells.iter()).map(|c|c.paragraphs.iter().map(|p|p.runs.iter().map(|r|r.text.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n")).collect::<Vec<_>>();
   assert_eq!(cells(&native),cells(&d),"{name}: cell text changed");
   let breaks=|doc:&Document|doc.paragraphs.iter().filter(|p|p.page_break_before).count();assert_eq!(breaks(&d),breaks(&native),"{name}: page break count changed");
   let native_fidelity=native.paragraphs==d.paragraphs&&native.tables==d.tables;
   eprintln!("{name}: exact supported-model formatting through native control: {native_fidelity}");if !native_fidelity{let p_diff=d.paragraphs.iter().zip(&native.paragraphs).filter(|(a,b)|a!=b).count();let table_diff=d.tables.iter().zip(&native.tables).filter(|(a,b)|a!=b).count();eprintln!("{name}: changed model paragraphs {p_diff}, changed tables {table_diff}; paragraph counts {}/{}",d.paragraphs.len(),native.paragraphs.len());for(i,(a,b))in d.paragraphs.iter().zip(&native.paragraphs).enumerate(){if a!=b{eprintln!("paragraph {i}: runs differ={}, alignment differs={}, spacing differs={}, heading differs={}, list differs={}, break differs={}",a.runs!=b.runs,a.align!=b.align,a.spacing!=b.spacing,a.heading!=b.heading,a.list!=b.list,a.page_break_before!=b.page_break_before);eprintln!("run lengths: {:?} -> {:?}",a.runs.iter().map(|r|r.text.encode_utf16().count()).collect::<Vec<_>>(),b.runs.iter().map(|r|r.text.encode_utf16().count()).collect::<Vec<_>>());let aa=a.runs.iter().flat_map(|r|r.text.chars().map(|_|&r.style)).collect::<Vec<_>>();let bb=b.runs.iter().flat_map(|r|r.text.chars().map(|_|&r.style)).collect::<Vec<_>>();let delta=aa.iter().zip(bb.iter()).position(|(x,y)|x!=y);eprintln!("first differing character style: {delta:?}");if let Some(k)=delta{eprintln!("style mismatch: {:?} -> {:?}",aa[k],bb[k]);}}}}
   if std::env::var_os("OFFICE_STRICT_FIDELITY").is_some(){assert!(native_fidelity,"{name}: native supported-formatting fidelity gate failed");}
   let dc=GetDC(null_mut());let pages=paginate(s.edit,dc,d.setup);ReleaseDC(null_mut(),dc);assert!(!pages.is_empty(),"{name}: no complete page map");assert_eq!(pages.last().unwrap().max,raw_units(s.edit).unwrap().len() as i32);
   eprintln!("{name}: {} measured pages, {} tables; native text, cells, breaks and serialization passed",pages.len(),d.tables.len());s.dirty=false;DestroyWindow(hwnd);
  }
 }}
}








#[cfg(test)]
#[test]fn font_binding_probe(){unsafe{
 let hwnd=create(null_mut(),true,None,false);let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA)as *mut State;let e=(*p).edit;
 let mut d=Document::from_text("English தமிழ் العربية");d.paragraphs[0].runs[0].style.font="Arial".into();load_document(e,&d).unwrap();let n=raw_units(e).unwrap().len()as i32;for i in 0..n{select_range(e,i,i+1);let c=char_fmt(e);eprintln!("{i} effects {:x} face {}",c.effects,from_cf(&c).font);}
 (*p).dirty=false;DestroyWindow(hwnd);
}}


#[cfg(test)]
#[test]fn multilingual_font_roundtrip_after_edit(){unsafe{
 let hwnd=create(null_mut(),true,None,false);assert!(!hwnd.is_null());let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA)as *mut State;let s=&mut *p;
 let mut d=Document::from_text("English café — தமிழ் — العربية");
 let st=&mut d.paragraphs[0].runs[0].style;st.font="Arial".into();st.script_fonts.hansi=Some("Georgia".into());st.script_fonts.east_asia=Some("Microsoft YaHei".into());st.script_fonts.cs=Some("Nirmala UI".into());st.script_fonts.cs_size=Some(36);
 let dir=std::env::temp_dir().join(format!("office-mixed-font-{}",std::process::id()));fs::create_dir(&dir).unwrap();let input=dir.join("source.docx");let output=dir.join("edited.docx");docx::atomic_write(&input,&docx::encode_docx(&d).unwrap()).unwrap();
 open_input(s,&input).unwrap();assert_eq!(extract(s.edit).unwrap(),d);
 select_range(s.edit,7,7);send(s.edit,0xc2,1,wide(" revised").as_ptr()as isize);
 let before=extract(s.edit).unwrap().plain();assert!(before.contains("\u{ba4}")&&before.contains("\u{627}"));for(old,new)in [("\u{ba4}\u{bae}\u{bbf}\u{bb4}\u{bcd}","\u{ba4}\u{bae}\u{bbf}\u{bb4}\u{bcd} \u{bae}\u{bca}\u{bb4}\u{bbf}"),("\u{627}\u{644}\u{639}\u{631}\u{628}\u{64a}\u{629}","\u{627}\u{644}\u{639}\u{631}\u{628}\u{64a}\u{629} \u{644}\u{63a}\u{629}")]{let text=extract(s.edit).unwrap().plain();let at=text.find(old).unwrap();let lo=text[..at].encode_utf16().count()as i32;let hi=lo+old.encode_utf16().count()as i32;select_range(s.edit,lo,hi);send(s.edit,0xc2,1,wide(new).as_ptr()as isize);}let edited=extract(s.edit).unwrap();assert_eq!(edited.plain(),"English revised café — தமிழ் மொழி — العربية لغة");assert!(edited.paragraphs[0].runs.iter().all(|r|r.style.font=="Arial"&&r.style.script_fonts==d.paragraphs[0].runs[0].style.script_fonts));
 let bytes=docx::encode_docx(&edited).unwrap();docx::atomic_write(&output,&bytes).unwrap();let restored=docx::read_docx(&output).unwrap();assert_eq!(restored,edited);open_input(s,&output).unwrap();assert_eq!(extract(s.edit).unwrap(),edited);
 let mut archive=zip::ZipArchive::new(io::Cursor::new(bytes)).unwrap();let mut xml=String::new();use std::io::Read;archive.by_name("word/document.xml").unwrap().read_to_string(&mut xml).unwrap();for attr in ["w:ascii=\"Arial\"","w:hAnsi=\"Georgia\"","w:eastAsia=\"Microsoft YaHei\"","w:cs=\"Nirmala UI\"","<w:szCs w:val=\"36\"/>"]{assert!(xml.contains(attr),"missing {attr}");}
 s.dirty=false;DestroyWindow(hwnd);fs::remove_file(input).unwrap();fs::remove_file(output).unwrap();fs::remove_dir(dir).unwrap();
}}
#[cfg(test)]
#[test]fn layout_large_document_benchmark(){unsafe{
 let hwnd=create(null_mut(),true,None,false);let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA)as *mut State;let s=&mut *p;let mut d=Document::default();
 for i in 0..120{for j in 0..20{let mut para=Document::from_text(&format!("Page {i} line {j}: English தமிழ் العربية layout text repeated for performance.")).paragraphs.remove(0);para.page_break_before=i>0&&j==0;d.paragraphs.push(para);}}
 let start=std::time::Instant::now();load_document(s.edit,&d).unwrap();let loaded=start.elapsed();let dc=GetDC(null_mut());let now=std::time::Instant::now();let a=paginate(s.edit,dc,s.setup);let measured=now.elapsed();assert!(a.len()>=120);assert_eq!(a.last().unwrap().max,raw_units(s.edit).unwrap().len()as i32);
 s.pages.clear();ensure_pages(s);let cp=a[50].min;select_range(s.edit,cp,cp);let now=std::time::Instant::now();send(s.edit,0xc2,1,wide("edit ").as_ptr()as isize);ensure_pages(s);let b=s.pages.clone();let reflow=now.elapsed();let reference=paginate(s.edit,dc,s.setup);assert_eq!(b.iter().map(|r|(r.min,r.max)).collect::<Vec<_>>(),reference.iter().map(|r|(r.min,r.max)).collect::<Vec<_>>(),"optimized reflow must equal a full reference");assert!(b.len()>=120);assert_eq!(b.last().unwrap().max,raw_units(s.edit).unwrap().len()as i32);
 eprintln!("BENCH pages={} UTF16={} load={:?} first_layout={:?} edit_and_reflow={:?}",a.len(),a.last().unwrap().max,loaded,measured,reflow);
 assert!(reflow<std::time::Duration::from_secs(2),"bounded hard-segment reflow outside 2-second development ceiling");
 ReleaseDC(null_mut(),dc);s.dirty=false;DestroyWindow(hwnd);
}}
#[cfg(test)]
#[test]fn logical_edit_across_measured_page_boundary(){unsafe{
 let hwnd=create(null_mut(),true,None,false);let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA)as *mut State;let s=&mut *p;let mut d=Document::from_text("First page\nSecond page");d.paragraphs[1].page_break_before=true;load_document(s.edit,&d).unwrap();let dc=GetDC(null_mut());let a=paginate(s.edit,dc,s.setup);assert_eq!(a.len(),2);let cp=a[1].min;select_range(s.edit,cp-2,cp+2);assert_eq!(selection(s.edit).max-selection(s.edit).min,4);let original=raw_units(s.edit).unwrap();
 send(s.edit,0xc2,1,wide("X").as_ptr()as isize);let changed=raw_units(s.edit).unwrap();assert_ne!(changed,original);send(s.edit,EM_UNDO,0,0);assert_eq!(raw_units(s.edit).unwrap(),original);assert_eq!(extract(s.edit).unwrap(),d);
 select_range(s.edit,cp-2,cp+2);send(s.edit,0xc2,1,wide("").as_ptr()as isize);assert_ne!(raw_units(s.edit).unwrap(),original);send(s.edit,EM_UNDO,0,0);assert_eq!(raw_units(s.edit).unwrap(),original);select_range(s.edit,cp,cp);send(s.edit,0xc2,1,wide("typed ").as_ptr()as isize);assert_ne!(raw_units(s.edit).unwrap(),original);send(s.edit,EM_UNDO,0,0);assert_eq!(raw_units(s.edit).unwrap(),original);let b=paginate(s.edit,dc,s.setup);assert_eq!(b.len(),2);ReleaseDC(null_mut(),dc);s.dirty=false;DestroyWindow(hwnd);
}}




#[cfg(test)]
#[test]fn create_visual_comparison_fixture(){unsafe{
 let Some(root)=std::env::var_os("OFFICE_STAGE1_FIXTURE_DIR")else{return;};let root=PathBuf::from(root);let mut d=Document::default();
 for i in 0..105{let mut p=Document::from_text(&format!("Paragraph {i:03}: English abc — தமிழ் மொழி — العربية لغة. This is a synthetic document for comparing actual line and page breaks in office applications. The same text is repeated so page transitions can be checked by paragraph number.")).paragraphs.remove(0);p.runs[0].style.font="Arial".into();p.runs[0].style.script_fonts.cs=Some("Nirmala UI".into());p.page_break_before=i==50;d.paragraphs.push(p);}
 let path=root.join("Layout-Comparison.docx");docx::atomic_write(&path,&docx::encode_docx(&d).unwrap()).unwrap();
 let hwnd=create(null_mut(),true,None,false);let ptr=GetWindowLongPtrW(hwnd,GWLP_USERDATA)as *mut State;let s=&mut *ptr;load_document(s.edit,&d).unwrap();let dc=GetDC(null_mut());let pages=complete_pages(s.edit,dc,d.setup).unwrap();ReleaseDC(null_mut(),dc);assert!(pages.len()>2);
 export_pdf(s.edit,d.setup,&d.parts,&root.join("Layout-Comparison-Native.pdf")).unwrap();
 let raw=String::from_utf16_lossy(&raw_units(s.edit).unwrap());let units=raw.encode_utf16().collect::<Vec<_>>();let mut report=format!("Native page count: {}\nSynthetic fixture. PDF uses native measured pages. Word/WPS visual results not yet recorded.\n",pages.len());for(i,r)in pages.iter().enumerate(){report.push_str(&format!("Page {}: UTF16 {}..{} | starts: {}\n",i+1,r.min,r.max,String::from_utf16_lossy(&units[r.min as usize..(r.min as usize+60).min(r.max as usize)]).replace('\r'," ")));}fs::write(root.join("Layout-Comparison-Native.txt"),report).unwrap();s.dirty=false;DestroyWindow(hwnd);
}}

#[cfg(test)]#[test]fn basic_format_commands_and_palette_roundtrip(){unsafe{
 let h=create(null_mut(),true,None,false);assert!(!h.is_null());let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State;let edit=(*p).edit;
 load_document(edit,&Document::from_text("Example")).unwrap();select_range(edit,0,7);
 for(cmd,bit)in [(Cmd::Bold,CFM_BOLD),(Cmd::Italic,CFM_ITALIC),(Cmd::Underline,CFM_UNDERLINE),(Cmd::Strike,CFM_STRIKE)]{command(h,p,cmd);assert_ne!(char_fmt(edit).effects&bit,0);}
 apply_swatch(edit,true,Some(0x00ffff));apply_swatch(edit,false,Some(0x4472c4));let d=extract(edit).unwrap();let r=&d.paragraphs[0].runs[0];assert_eq!(r.style.color,0x4472c4);assert_eq!(r.style.background,Some(0x00ffff));assert_eq!(docx::read_docx_reader(io::Cursor::new(docx::encode_docx(&d).unwrap())).unwrap(),d);
 apply_swatch(edit,true,None);apply_swatch(edit,false,None);assert_eq!(from_cf(&char_fmt(edit)).background,None);
 command(h,p,Cmd::ClearFormat);let style=from_cf(&char_fmt(edit));assert!(!style.bold&&!style.italic&&!style.underline&&!style.strike);assert_eq!(style.script,Script::Normal);
 for(cmd,v)in [(Cmd::Left,1),(Cmd::Center,3),(Cmd::Right,2),(Cmd::Justify,4)]{command(h,p,cmd);let mut f=pf();send(edit,EM_GETPARAFORMAT,0,&mut f as *mut _ as isize);assert_eq!(f.alignment,v);}
 (*p).dirty=false;DestroyWindow(h);
}}

#[cfg(test)]#[test]fn native_save_statistics_and_page_border_roundtrip(){unsafe{
 let h=create(null_mut(),true,None,false);assert!(!h.is_null());
 let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State;
 let dir=std::env::temp_dir().join(format!("rustoffice-save-test-{}",std::process::id()));
 fs::create_dir_all(&dir).unwrap();let output=dir.join("save.docx");
 let d=Document::from_text("First paragraph\nSecond paragraph");
 load_document((*p).edit,&d).unwrap();count(&mut *p);assert_eq!((*p).words,4);assert_eq!((*p).chars,32);
 (*p).path=Some(output.clone());(*p).setup.border=true;(*p).dirty=true;
 assert!(save(h,p,false));assert!(!(*p).dirty);
 let first=docx::read_docx(&output).unwrap();assert_eq!(first.plain(),d.plain());assert!(first.setup.border);
 select_range((*p).edit,0,5);send((*p).edit,0xc2,1,wide("Edited").as_ptr() as isize);(*p).dirty=true;
 assert!(save(h,p,false));let second=docx::read_docx(&output).unwrap();assert_eq!(second.plain(),"Edited paragraph\nSecond paragraph");assert!(second.setup.border);
 fs::remove_file(output).unwrap();fs::remove_dir(dir).unwrap();(*p).dirty=false;DestroyWindow(h);
}}
#[cfg(test)]#[path="preserve_native_tests.rs"] mod preserve_native_tests;

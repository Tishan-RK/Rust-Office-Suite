use super::*;
use std::collections::HashMap;
use std::io::Write;
fn bad(s:impl Into<String>)->io::Error{io::Error::other(s.into())}

// RFC 4180-style quoted CSV, strict rectangular rows and bounded UTF-8.
pub(super) fn csv(text:&str)->io::Result<Vec<Vec<String>>>{
 if text.len()>1024*1024{return Err(bad("CSV exceeds 1 MB."));}
 let mut rows=vec![];let mut row=vec![];let mut field=String::new();
 let mut it=text.trim_start_matches('\u{feff}').chars().peekable();let(mut quoted,mut closed)=(false,false);
 while let Some(c)=it.next(){
  if quoted {if c=='"'{if it.peek()==Some(&'"'){it.next();field.push('"');}else{quoted=false;closed=true;}}else{field.push(c);}continue;}
  if closed&&!matches!(c,','|'\r'|'\n'){return Err(bad("Unexpected text after quoted CSV value."));}
  match c{'"' if field.is_empty()&&!closed=>quoted=true,'"'=>return Err(bad("Unexpected quote in CSV.")),','=>{row.push(std::mem::take(&mut field));closed=false;},'\r'|'\n'=>{if c=='\r'&&it.peek()==Some(&'\n'){it.next();}row.push(std::mem::take(&mut field));rows.push(std::mem::take(&mut row));closed=false;},_=>field.push(c)}
  if rows.len()>101||row.len()>64||field.len()>16384{return Err(bad("CSV limit: 100 records, 64 columns, 16 KB per value."));}
 }
 if quoted{return Err(bad("Unclosed quoted CSV value."));}
 if !field.is_empty()||!row.is_empty()||closed{row.push(field);rows.push(row);}
 if rows.len()<2||rows.len()>101||rows[0].is_empty()||rows[0].len()>64||rows.iter().any(|r|r.len()!=rows[0].len()||r.iter().any(|v|v.len()>16384)){return Err(bad("CSV requires a header and 1–100 equally sized records."));}
 let mut seen=std::collections::HashSet::new();
 if rows[0].iter().any(|k|k.is_empty()||k.len()>64||!k.chars().all(|c|c.is_alphanumeric()||matches!(c,'_'|' ' | '-'))||!seen.insert(k)){return Err(bad("Use unique, nonempty CSV column names (letters, numbers, spaces, underscores or hyphens)."));}
 std::result::Result::Ok(rows)
}
fn replace_fields(text:&str,values:&HashMap<&str,&str>,count:&mut usize)->io::Result<String>{
 let mut out=String::new();let mut rest=text;
 while let Some(i)=rest.find("{{"){out.push_str(&rest[..i]);let after=&rest[i+2..];let end=after.find("}}").ok_or_else(||bad("Unclosed or split merge field. Type each field using one formatting style."))?;let key=after[..end].trim();let value=values.get(key).ok_or_else(||bad(format!("CSV has no column named {key}.")))?;out.push_str(value);*count+=1;rest=&after[end+2..];if out.len()>MAX_TEXT*4{return Err(bad("Merged text exceeds limit."));}}
 if rest.contains("}}"){return Err(bad("Split or unmatched merge field."));}out.push_str(rest);std::result::Result::Ok(out)
}
pub(super) fn merge(template:&Document,headers:&[String],data:&[String])->io::Result<Document>{
 if headers.len()!=data.len(){return Err(bad("Incorrect record width."));}
 let map:HashMap<&str,&str>=headers.iter().map(String::as_str).zip(data.iter().map(String::as_str)).collect();let mut output=template.clone();let mut count=0;let mut units=0;
 for p in output.paragraphs.iter_mut().chain(output.tables.iter_mut().flat_map(|t|t.rows.iter_mut().flat_map(|r|r.cells.iter_mut().flat_map(|c|c.paragraphs.iter_mut())))){
  for r in &mut p.runs{if r.style.image.is_none(){if r.style.link.is_some()&&r.text.contains("{{"){return Err(bad("Merge fields inside web links are unsupported."));}r.text=replace_fields(&r.text,&map,&mut count)?;units+=r.text.encode_utf16().count();if units>MAX_TEXT{return Err(bad("Merged document exceeds text limit."));}}}
 }
 output.parts.header=replace_fields(&output.parts.header,&map,&mut count)?;output.parts.footer=replace_fields(&output.parts.footer,&map,&mut count)?;
 for d in &mut output.parts.pool{let d=std::sync::Arc::make_mut(d);for r in d.paragraphs.iter_mut().chain(d.tables.iter_mut().flat_map(|t|t.rows.iter_mut().flat_map(|r|r.cells.iter_mut().flat_map(|c|c.paragraphs.iter_mut())))).flat_map(|p|p.runs.iter_mut()){if r.style.image.is_none()&&r.text.contains("{{"){r.text=replace_fields(&r.text,&map,&mut count)?;}}}
 if count==0{return Err(bad("No merge fields found. Type {{Column Name}} in the document."));}output.parts.validate()?;std::result::Result::Ok(output)
}
pub(super) fn merge_files(template:&Document,rows:&[Vec<String>],dir:&Path)->io::Result<usize>{
 // Validate every record before creating a new directory; never replace existing files.
 let mut files=vec![];let mut total=0usize;
 for data in &rows[1..]{let bytes=docx::encode_docx(&merge(template,&rows[0],data)?)?;total+=bytes.len();if total>64*1024*1024{return Err(bad("Merged output exceeds 64 MB."));}files.push(bytes);}
 fs::create_dir(dir)?;
 for (i,bytes) in files.iter().enumerate(){let path=dir.join(format!("Merged-{:03}.docx",i+1));let result=fs::OpenOptions::new().create_new(true).write(true).open(&path).and_then(|mut f|f.write_all(bytes));if let Err(e)=result{return Err(bad(format!("Merge stopped after {i} complete files in {}: {e}",dir.display())));}}
 std::result::Result::Ok(files.len())
}
pub(super) unsafe fn csv_dialog(hwnd:HWND)->Option<PathBuf>{unsafe{
 let mut buf=vec![0u16;32768];let filter:Vec<u16>="CSV data (*.csv)\0*.csv\0\0".encode_utf16().collect();let mut o:OPENFILENAMEW=std::mem::zeroed();o.lStructSize=std::mem::size_of::<OPENFILENAMEW>() as u32;o.hwndOwner=hwnd;o.lpstrFilter=filter.as_ptr();o.nFilterIndex=1;o.lpstrFile=buf.as_mut_ptr();o.nMaxFile=buf.len() as u32;o.Flags=OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER|OFN_FILEMUSTEXIST;
 if GetOpenFileNameW(&mut o)==0{return None;}use std::os::windows::ffi::OsStringExt;Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..buf.iter().position(|x|*x==0).unwrap_or(buf.len())])))
}}
pub(super) unsafe fn mail_merge(hwnd:HWND,s:&mut State)->io::Result<Option<String>>{unsafe{
 let msg="Type merge fields as {{Column Name}} using the exact CSV headers. Select a UTF-8 CSV with a header row. Each record creates a separate DOCX in a new folder beside the CSV. The original document and CSV are not changed.";
 if MessageBoxW(hwnd,wide(msg).as_ptr(),wide("Mail merge").as_ptr(),MB_OKCANCEL|MB_ICONINFORMATION)==IDCANCEL{return std::result::Result::Ok(None);}
 let Some(path)=csv_dialog(hwnd)else{return std::result::Result::Ok(None)};if fs::metadata(&path)?.len()>1024*1024{return Err(bad("CSV exceeds 1 MB."));}let data=csv(&fs::read_to_string(&path)?)?;
 let doc=hf::current(s)?;let preview=merge(&doc,&data[0],&data[1])?;drop(preview);
 let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();let dir=path.with_file_name(format!("RustOffice-Merge-{stamp}"));
 if MessageBoxW(hwnd,wide(&format!("Create {} DOCX files in\n{}?",data.len()-1,dir.display())).as_ptr(),wide("Confirm mail merge").as_ptr(),MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION)!=IDYES{return std::result::Result::Ok(None);}
 let n=merge_files(&doc,&data,&dir)?;std::result::Result::Ok(Some(format!("Created {n} merged documents: {}",dir.display())))
}}

// Original geometric shapes with transparent backgrounds, generated as valid PNGs.
fn crc(bytes:&[u8])->u32{let mut c=!0u32;for &b in bytes{c^=b as u32;for _ in 0..8{c=(c>>1)^(0xedb88320u32&0u32.wrapping_sub(c&1));}}!c}
pub(super) fn chunk(out:&mut Vec<u8>,tag:&[u8;4],data:&[u8]){out.extend((data.len() as u32).to_be_bytes());let start=out.len();out.extend(tag);out.extend(data);out.extend(crc(&out[start..]).to_be_bytes());}
#[derive(Debug,PartialEq,Eq)]pub(super) struct Issue{pub start:usize,pub len:usize,pub label:String,pub suggestions:Vec<String>}
pub(super) fn grammar(units:&[u16])->Vec<Issue>{
 let mut issues=vec![];let mut i=0;let mut previous:Option<(usize,usize)>=None;
 while i<units.len()&&issues.len()<50{
  if units[i]==32{let start=i;while i<units.len()&&units[i]==32{i+=1;}if i-start>1{issues.push(Issue{start,len:i-start,label:"Repeated spaces".into(),suggestions:vec![" ".into()]});}continue;}
  if (units[i] as u32)<128&&(units[i] as u8).is_ascii_alphabetic(){let start=i;while i<units.len()&&units[i]<128&&(units[i] as u8).is_ascii_alphabetic(){i+=1;}if let Some((a,b))=previous{if units[b..start].iter().all(|&u|u==32)&&String::from_utf16_lossy(&units[a..b]).eq_ignore_ascii_case(&String::from_utf16_lossy(&units[start..i])){issues.push(Issue{start:b,len:i-b,label:"Repeated word (check context)".into(),suggestions:vec!["".into()]});}}previous=Some((start,i));continue;}previous=None;i+=1;
 }issues
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn csv_and_merge(){let rows=csv("Name,Amount\r\n\"Lee, Ana\",\"10\"\r\nBob,20").unwrap();assert_eq!(rows[1][0],"Lee, Ana");let mut d=Document::from_text("Dear {{Name}}, total {{Amount}}.");d.paragraphs[0].runs[0].style.bold=true;let m=merge(&d,&rows[0],&rows[1]).unwrap();assert_eq!(m.paragraphs[0].runs[0].text,"Dear Lee, Ana, total 10.");assert!(m.paragraphs[0].runs[0].style.bold);assert!(csv("Name,Name\na,b").is_err());assert!(merge(&Document::from_text("{{Missing}}"),&rows[0],&rows[1]).is_err());}
 #[test]fn shapes_and_proofing(){let u:Vec<_>="I  I like it.".encode_utf16().collect();let e=grammar(&u);assert_eq!(e.len(),2);assert_eq!(e[1].start,1);}
}

// Windows spell-check COM API. No document text leaves the installed local provider.
struct Com(*mut c_void);
impl Drop for Com{fn drop(&mut self){if !self.0.is_null(){unsafe{let f:unsafe extern "system" fn(*mut c_void)->u32=std::mem::transmute(self.slot(2));f(self.0);}}}}
impl Com{unsafe fn slot(&self,i:usize)->usize{unsafe{*(*(self.0 as *const *const usize)).add(i)}}}
struct Apartment(bool);
impl Drop for Apartment{fn drop(&mut self){if self.0{unsafe{CoUninitialize();}}}}
fn hr(h:i32)->io::Result<()>{if h<0{Err(bad(format!("Windows spelling engine error 0x{:08X}",h as u32)))}else{std::result::Result::Ok(())}}
pub(super) fn spelling(units:&[u16],lang:&str)->io::Result<Vec<Issue>>{unsafe{
 use windows_sys::core::GUID;
 let init=CoInitializeEx(null_mut(),COINIT_APARTMENTTHREADED as u32);if init<0&&init!=0x80010106u32 as i32{return Err(bad("Cannot initialise Windows spell checking."));}let _apt=Apartment(init>=0);
 let cls=GUID::from_u128(0x7ab36653_1796_484b_bdfa_e74f1db7c1dc);let iid=GUID::from_u128(0x8e018a9d_2415_4677_bf08_794ea61f94bb);
 let mut ptr=null_mut();hr(CoCreateInstance(&cls,null_mut(),CLSCTX_INPROC_SERVER,&iid,&mut ptr))?;if ptr.is_null(){return Err(bad("Windows spell checking unavailable."));}let factory=Com(ptr);
 let create:unsafe extern "system" fn(*mut c_void,*const u16,*mut *mut c_void)->i32=std::mem::transmute(factory.slot(5));let mut checker=null_mut();
 hr(create(factory.0,wide(lang).as_ptr(),&mut checker))?;if checker.is_null(){return Err(bad("No installed spelling dictionary for this language."));}let checker=Com(checker);
 // Preserve offsets, map editor internal controls to whitespace, limit single check.
 let mut text:Vec<u16>=units.iter().take(20000).map(|&u|if u<32||u>=65529{32}else{u}).collect();text.push(0);
 let check:unsafe extern "system" fn(*mut c_void,*const u16,*mut *mut c_void)->i32=std::mem::transmute(checker.slot(4));let mut enumeration=null_mut();hr(check(checker.0,text.as_ptr(),&mut enumeration))?;if enumeration.is_null(){return std::result::Result::Ok(vec![]);}let enumeration=Com(enumeration);
 let next:unsafe extern "system" fn(*mut c_void,*mut *mut c_void)->i32=std::mem::transmute(enumeration.slot(3));let mut result=vec![];
 for _ in 0..50{let mut e=null_mut();let code=next(enumeration.0,&mut e);hr(code)?;if code!=0||e.is_null(){break;}let e=Com(e);
  let get=|i|->io::Result<u32>{let f:unsafe extern "system" fn(*mut c_void,*mut u32)->i32=std::mem::transmute(e.slot(i));let mut v=0;hr(f(e.0,&mut v))?;std::result::Result::Ok(v)};
  let start=get(3)? as usize;let len=get(4)? as usize;let action=get(5)?;if len==0||start.checked_add(len).is_none_or(|end|end>=text.len()){continue;}
  let word=String::from_utf16_lossy(&text[start..start+len]);let mut suggestions=vec![];
  let read_string=|p:*mut u16|->String{if p.is_null(){return String::new();}let mut n=0;while n<1024&&*p.add(n)!=0{n+=1;}let s=String::from_utf16_lossy(std::slice::from_raw_parts(p,n));CoTaskMemFree(p.cast());s};
  if action==2{let f:unsafe extern "system" fn(*mut c_void,*mut *mut u16)->i32=std::mem::transmute(e.slot(6));let mut p=null_mut();if f(e.0,&mut p)>=0&&!p.is_null(){suggestions.push(read_string(p));}}
  else if action==3{suggestions.push(String::new());}
  else if action==1{let suggest:unsafe extern "system" fn(*mut c_void,*const u16,*mut *mut c_void)->i32=std::mem::transmute(checker.slot(5));let mut list=null_mut();if suggest(checker.0,wide(&word).as_ptr(),&mut list)>=0&&!list.is_null(){let list=Com(list);let next:unsafe extern "system" fn(*mut c_void,u32,*mut *mut u16,*mut u32)->i32=std::mem::transmute(list.slot(3));for _ in 0..5{let mut p=null_mut();let mut n=0;let code=next(list.0,1,&mut p,&mut n);if code<0||n==0||p.is_null(){break;}suggestions.push(read_string(p));}}}
  if action!=0{result.push(Issue{start,len,label:format!("Spelling: {word}"),suggestions});}
 }std::result::Result::Ok(result)
}}
pub(super) unsafe fn proof(hwnd:HWND,s:&mut State,spell:bool)->io::Result<()>{unsafe{
 let units=raw_units(s.edit)?;let issues=if spell{let Some(i)=popup(hwnd,&["English (Australia)","English (United Kingdom)","English (United States)"])else{return std::result::Result::Ok(())};spelling(&units,["en-AU","en-GB","en-US"][i])?}else{grammar(&units)};
 if issues.is_empty(){s.status=if spell{"No spelling issues found in first 20,000 characters."}else{"No repeated words or spaces found."}.into();return std::result::Result::Ok(());}
 let labels:Vec<_>=issues.iter().map(|i|i.label.as_str()).collect();let Some(i)=popup(hwnd,&labels)else{return std::result::Result::Ok(())};let issue=&issues[i];select_range(s.edit,issue.start as i32,(issue.start+issue.len)as i32);send(s.edit,0xb7,0,0);
 let mut choices:Vec<String>=issue.suggestions.iter().map(|v|if v.is_empty(){"Delete selection".into()}else{format!("Replace with: {v}")}).collect();choices.push("Leave unchanged".into());let labels:Vec<_>=choices.iter().map(String::as_str).collect();
 if let Some(n)=popup(hwnd,&labels){if let Some(v)=issue.suggestions.get(n){send(s.edit,0xc2,1,wide(v).as_ptr() as isize);s.dirty=true;s.status="Correction applied. Run the check again for remaining issues.".into();}}
 std::result::Result::Ok(())
}}
#[cfg(test)]#[test]fn windows_spell_engine_probe(){let text:Vec<_>="This is a speling mistkae.".encode_utf16().collect();match spelling(&text,"en-US"){std::result::Result::Ok(issues)=>{assert!(issues.iter().any(|x|x.label.contains("speling")));eprintln!("Windows spell checking active: {issues:?}");},Err(e)=>eprintln!("Windows spell checking unavailable in test environment: {e}")}}

#[cfg(test)]#[test]fn native_advanced_integration(){unsafe{
 let hwnd=create(null_mut(),false,None,false);assert!(!hwnd.is_null());let s=&mut *(GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State);
 let mut d=Document::from_text("Body [[Footnote: Note & source]] [[Endnote: End note]] [[Comment: Check fact]]");
 d.parts.watermark="DRAFT".into();d.tables.push(Table::blank(1,2,2,6000));d.tables[0].rows[0].cells[1].paragraphs[0]=Document::from_text("Keep").paragraphs.remove(0);
 let dir=std::env::temp_dir().join(format!("office-advanced-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();let file=dir.join("notes.docx");docx::atomic_write(&file,&docx::encode_docx(&d).unwrap()).unwrap();if let Some(out)=std::env::var_os("OFFICE_ADVANCED_SAMPLES"){let out=PathBuf::from(out);fs::create_dir_all(&out).unwrap();fs::copy(&file,out.join("Notes-Watermark-Example.docx")).unwrap();let template=Document::from_text("Dear {{Name}},\nYour balance is {{Amount}}.\nThank you.");docx::atomic_write(&out.join("Mail-Merge-Template.docx"),&docx::encode_docx(&template).unwrap()).unwrap();fs::write(out.join("Mail-Merge-Data.csv"),"Name,Amount\r\nAlex,100\r\nJamie,200\r\n").unwrap();let (review,_)=docx::revision_copy(&Document::from_text("Original paragraph."),&Document::from_text("Revised paragraph.")).unwrap();docx::atomic_write(&out.join("Review-Copy-Example.docx"),&review).unwrap();}let read=docx::read_docx(&file).unwrap();assert_eq!(read.parts.watermark,"DRAFT");assert!(read.paragraphs[0].runs.iter().any(|r|r.text.contains("[[Footnote: Note & source]]")));assert!(read.paragraphs[0].runs.iter().any(|r|r.text.contains("[[Comment: Check fact]]")));
 load_template(s,&d).unwrap();let raw=raw_units(s.edit).unwrap();let i=raw.iter().position(|&u|u==65529).unwrap();select_range(s.edit,(i+2)as i32,(i+2)as i32);grid_ui::rebuild(s,|t,a|{grid_ui::add_column(t,a.0,a.1,true)?;std::result::Result::Ok((0,1))}).unwrap();let a=extract(s.edit).unwrap();assert_eq!(a.tables[0].rows[0].cells.len(),3);assert_eq!(a.tables[0].rows[0].cells[2].paragraphs[0].runs[0].text,"Keep");
 select_range(s.edit,0,0);let shape=crate::objects::Object::new(1800,1800,crate::objects::Kind::Shape(crate::objects::Shape::named("star5")));insert_picture(s.edit,crate::objects::image(shape).unwrap()).unwrap();assert!(extract(s.edit).unwrap().paragraphs.iter().flat_map(|p|&p.runs).any(|r|r.style.image.is_some()));
 let csv=csv("Name,Amount\nA,10\nB,20").unwrap();let output=dir.join("merge");assert_eq!(merge_files(&Document::from_text("{{Name}} owes {{Amount}}"),&csv,&output).unwrap(),2);assert!(merge_files(&Document::from_text("{{Name}}"),&csv,&output).is_err());assert_eq!(docx::read_docx(&output.join("Merged-002.docx")).unwrap().paragraphs[0].runs[0].text,"B owes 20");
 for path in [file,output.join("Merged-001.docx"),output.join("Merged-002.docx")]{fs::remove_file(path).unwrap();}fs::remove_dir(output).unwrap();fs::remove_dir(dir).unwrap();DestroyWindow(hwnd);
}}
pub(super) unsafe fn compare_copy(hwnd:HWND,s:&mut State)->io::Result<Option<String>>{unsafe{
 if MessageBoxW(hwnd,wide("Select an earlier DOCX version. This creates a separate Word review copy with real insertion/deletion markup for uniformly formatted text changes in corresponding paragraphs. It does not track typing live or alter either source.").as_ptr(),wide("Compare versions").as_ptr(),MB_OKCANCEL|MB_ICONINFORMATION)==IDCANCEL{return std::result::Result::Ok(None);}
 let Some(path)=dialog(hwnd,false,"")else{return std::result::Result::Ok(None)};if ext(&path)!="docx"{return Err(bad("Choose an earlier DOCX file."));}
 let old=docx::read_docx(&path)?;let new=hf::current(s)?;let(bytes,count)=docx::revision_copy(&old,&new)?;
 let Some(out)=dialog(hwnd,true,"Review-Copy.docx")else{return std::result::Result::Ok(None)};if ext(&out)!="docx"||out.exists(){return Err(bad("Choose a new, unused DOCX filename; existing files are protected."));}
 fs::OpenOptions::new().create_new(true).write(true).open(&out)?.write_all(&bytes)?;std::result::Result::Ok(Some(format!("Review copy exported: {count} changed paragraphs. Open in Word-compatible review software to accept or reject.")))
}}


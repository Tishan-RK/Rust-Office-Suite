use super::*;
use docx::preserve::tests::{entry,package,RICH};
const DOC:&str="word/document.xml";
/// Open, type, format and save through the real control and the real Save path.
#[test]fn native_edit_preserves_unsupported_content(){unsafe{
    let dir=std::env::temp_dir().join(format!("office-preserve-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();let (input,output)=(dir.join("in.docx"),dir.join("out.docx"));let source=package(RICH);fs::write(&input,&source).unwrap();
    let h=create(null_mut(),true,None,false);assert!(!h.is_null());let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State;
    open_input(&mut *p,&input).unwrap();{let s=&mut *p;assert!(s.origin.is_some(),"{}",s.status);assert!(s.status.contains("kept"),"{}",s.status);assert_eq!(docx_output(s).unwrap().0,source,"unedited output must be the original package");}
    let edit=(*p).edit;let find=|t:&str|{let raw=raw_units(edit).unwrap();let q:Vec<u16>=t.encode_utf16().collect();raw.windows(q.len()).position(|v|v==q).unwrap_or_else(||panic!("{t} not displayed")) as i32};
    let at=find("small capitals");select_range(edit,at,at+5);send(edit,0xc2,1,wide("large").as_ptr() as isize);
    let at=find("Fifth item");select_range(edit,at,at+5);command(h,p,Cmd::Bold);
    let at=find("alpha");select_range(edit,at+5,at+5);send(edit,0xc2,1,wide("bet").as_ptr() as isize);
    (*p).path=Some(output.clone());(*p).protected=None;(*p).dirty=true;assert!(save(h,p,false));{let s=&*p;assert_eq!(s.status,"Saved");}
    let saved=fs::read(&output).unwrap();let x=entry(&saved,DOC);
    for keep in ["<w:smallCaps/>",r#"w:themeColor="accent2""#,r#"<w:cols w:num="2" w:space="708"/>"#,r#"<w:gridSpan w:val="2"/>"#,"w:txbxContent","<m:oMath>","TOC \\o",r#"<w:ilvl w:val="1"/><w:numId w:val="7"/>"#,"<w:delText>removed</w:delText>",r#"<w:commentRangeStart w:id="3"/>"#,"<w:tblHeader/>","<w:alias w:val=\"Client\"/>",r#"<w:pgNumType w:start="3"/>"#]{assert!(x.contains(keep),"lost {keep}");}
    assert!(x.contains("large capitals")&&x.contains("alphabet")&&x.contains(r#"<w:b w:val="1"/>"#));
    for part in ["word/styles.xml","word/numbering.xml","word/theme/theme1.xml","word/header9.xml","word/comments.xml","customXml/item1.xml"]{assert_eq!(entry(&saved,part),entry(&source,part),"{part}");}
    // A second save works from the file just written.
    let at=find("Client name");select_range(edit,at,at+6);send(edit,0xc2,1,wide("Customer").as_ptr() as isize);(*p).dirty=true;
    snapshot(&mut *p,&dir).unwrap();let recovery=(*p).recovery.clone().unwrap();assert!(entry(&fs::read(&recovery).unwrap(),DOC).contains("w:txbxContent"));
    assert!(save(h,p,false));let x=entry(&fs::read(&output).unwrap(),DOC);assert!(x.contains("Customer name")&&x.contains("large capitals")&&x.contains(r#"<w:alias w:val="Client"/>"#));
    // Another document must not inherit this package.
    blank(&mut *p);assert!((*p).origin.is_none());(*p).dirty=false;DestroyWindow(h);fs::remove_dir_all(dir).unwrap();
}}
/// Every real fixture through the native control: open, type one word, save.
#[test]fn native_external_corpus(){unsafe{
    let Some(root)=std::env::var_os("OFFICE_PRESERVE_FIXTURES") else{eprintln!("NOT RUN: OFFICE_PRESERVE_FIXTURES absent");return;};
    let h=create(null_mut(),true,None,false);let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State;let (mut n,mut bad)=(0,0);
    for e in fs::read_dir(root).unwrap(){let path=e.unwrap().path();if ext(&path)!="docx"{continue;}let name=path.file_name().unwrap().to_string_lossy().into_owned();let source=fs::read(&path).unwrap();
        let t=std::time::Instant::now();open_input(&mut *p,&path).unwrap_or_else(|e|panic!("{name}: {e}"));let opened=t.elapsed();let s=&mut *p;if s.origin.is_none(){println!("NOT PRESERVED {name}: {}",s.status);bad+=1;continue;}assert_eq!(docx_output(s).unwrap().0,source,"{name}");
        select_range(s.edit,0,0);send(s.edit,0xc2,1,wide("Edited ").as_ptr() as isize);let t=std::time::Instant::now();let (out,_)=docx_output(s).unwrap();if !s.save_note.is_empty(){println!("NOT PRESERVED {name}: {}",s.save_note);bad+=1;continue;}
        let (a,b)=(entry(&source,DOC),entry(&out,DOC));let tail=a.bytes().rev().zip(b.bytes().rev()).take_while(|(x,y)|x==y).count();println!("{name}: open {opened:?}, save {:?}, {} of {} source bytes after the edit identical",t.elapsed(),tail,a.len());n+=1;}
    println!("{n} preserved, {bad} not");assert!(n>0&&bad==0);(*p).dirty=false;DestroyWindow(h);
}}
/// The range reader must agree exactly with the message-based reader.
#[test]fn range_reader_matches_selection_reader(){unsafe{
    let h=create(null_mut(),true,None,false);let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State;
    // The Windows control, which still reads rich text files.
    let e=CreateWindowExW(0,wide("RICHEDIT50W").as_ptr(),wide("").as_ptr(),WS_CHILD|ES_MULTILINE as u32,0,0,400,500,h,null_mut(),GetModuleHandleW(null()),null());send(e,EM_EXLIMITTEXT,0,MAX_TEXT as isize);let mut docs=vec![("rich".to_owned(),docx::preserve::open(&package(RICH)).unwrap().document)];
    for i in 0..crate::templates::TEMPLATES.len(){docs.push((format!("template {i}"),crate::templates::build(i).unwrap()));}
    if let Some(root)=std::env::var_os("OFFICE_PRESERVE_FIXTURES"){for f in fs::read_dir(root).unwrap(){let f=f.unwrap().path();let b=fs::read(&f).unwrap();if b.len()<20_000{docs.push((f.display().to_string(),docx::preserve::open(&b).unwrap().document));}}}
    let (mut slow,mut fast)=(std::time::Duration::ZERO,std::time::Duration::ZERO);
    for (name,mut d) in docs{
        if d.paragraphs.len()>40{d.paragraphs.truncate(40);d.tables.retain(|t|t.at<=40);}
        load_document(e,&d).unwrap();let t=std::time::Instant::now();let a=extract_with(e,None).unwrap();slow+=t.elapsed();let r=crate::text_object::Reader::new(e);assert!(r.is_some());let t=std::time::Instant::now();let b=extract_with(e,r).unwrap();fast+=t.elapsed();
        for (k,(x,y)) in a.paragraphs.iter().zip(&b.paragraphs).enumerate(){assert_eq!(x,y,"{name} paragraph {k}");}assert_eq!(a,b,"{name}");
    }
    println!("selection reader {slow:?}, range reader {fast:?}");(*p).dirty=false;DestroyWindow(h);
}}
/// The hostile corpus through the real control: load, type, save, compare.
#[test]fn native_hostile_corpus(){unsafe{
    let Some(root)=std::env::var_os("OFFICE_HOSTILE_CORPUS") else{eprintln!("NOT RUN: OFFICE_HOSTILE_CORPUS absent");return;};
    let number=|k:&str,d:usize|std::env::var(k).ok().and_then(|v|v.parse().ok()).unwrap_or(d);let (shard,shards)=(number("OFFICE_SHARD",0),number("OFFICE_SHARDS",1));
    let h=create(null_mut(),true,None,false);let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State;let mut files:Vec<_>=fs::read_dir(root).unwrap().map(|e|e.unwrap().path()).filter(|p|ext(p)=="docx").collect();files.sort();
    let (mut good,mut simple,mut refused,mut failed)=(0,0,0,0);
    for f in files.iter().skip(shard).step_by(shards){
        let name=f.file_name().unwrap().to_string_lossy().into_owned();let source=fs::read(f).unwrap();if source.len()>600_000{continue;}
        let t=std::time::Instant::now();let result=open_input(&mut *p,f);let took=t.elapsed();if took.as_secs()>=3{println!("SLOW {name}: open {took:?}");}
        if let Err(e)=result{refused+=1;println!("REFUSED {name}: {e}");continue;}
        let s=&mut *p;if s.origin.is_none(){simple+=1;println!("SIMPLIFIED {name}: {}",s.status);continue;}
        let source=docx::preserve::normalize(&source).unwrap().into_owned();assert_eq!(docx_output(s).unwrap().0,source,"{name}");
        select_range(s.edit,0,0);send(s.edit,0xc2,1,wide("Edited ").as_ptr() as isize);
        let t=std::time::Instant::now();let out=docx_output(s);if t.elapsed().as_secs()>=3{println!("SLOW {name}: save {:?}",t.elapsed());}
        match out{std::result::Result::Ok(_) if !s.save_note.starts_with("Saved in simplified")=>good+=1,std::result::Result::Ok(_)=>{failed+=1;println!("FAILED {name}: {}",s.save_note);}Err(e)=>{failed+=1;println!("FAILED {name}: {e}");}}
        // The same edit once more, recorded as a tracked change.
        let before=docx::preserve::revisions(&source);let was=s.track;s.track=true;match docx_output(s){std::result::Result::Ok((b,_)) if s.save_note.is_empty()||!s.save_note.contains("racked")=>{if docx::preserve::revisions(&b)==before{println!("UNTRACKED {name}: no revision");}}std::result::Result::Ok(_)=>println!("UNTRACKED {name}: {}",s.save_note),Err(e)=>{failed+=1;println!("FAILED {name}: tracked {e}");}}s.track=was;
    }
    println!("SUMMARY preserved {good}, simplified {simple}, refused {refused}, failed {failed}");(*p).dirty=false;DestroyWindow(h);
}}
/// Exports carry real text. OFFICE_PDF_OUT=<dir> keeps the files for outside readers.
#[test]fn native_pdf_is_searchable(){unsafe{
    let h=create(null_mut(),true,None,false);let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State;let s=&mut *p;let keep=std::env::var_os("OFFICE_PDF_OUT").map(PathBuf::from);
    let mut docs=vec![];let mut d=Document::from_text("Quarterly report — résumé “quoted”\nPlain sentence with bold and italic words, then more words so that the line wraps at least once on an ordinary page of paper.\nதமிழ் மொழி ஆவணம்\nالعربية لغة جميلة\n中文 テスト 한국어\nLast line 12345.");
    d.paragraphs[0].heading=1;d.paragraphs[0].runs[0].style.size=40;d.paragraphs[0].runs[0].style.color=0x1f4e79;
    let st=|b,i,u,k,bg|docx::Style{bold:b,italic:i,underline:u,strike:k,background:bg,..Default::default()};
    d.paragraphs[1].runs=vec![docx::Run{text:"Plain sentence with ".into(),style:st(false,false,false,false,None)},docx::Run{text:"bold ".into(),style:st(true,false,false,false,None)},docx::Run{text:"italic ".into(),style:st(false,true,false,false,None)},docx::Run{text:"underlined ".into(),style:st(false,false,true,false,None)},docx::Run{text:"struck ".into(),style:st(false,false,false,true,None)},docx::Run{text:"highlighted".into(),style:st(false,false,false,false,Some(0xffff00))},docx::Run{text:" words, then more words so that the line wraps at least once on an ordinary page of paper.".into(),style:st(false,false,false,false,None)}];
    d.parts.header="Header text".into();d.parts.numbering=docx::Numbering::PageOfTotal;d.parts.watermark="DRAFT".into();docs.push(("mixed".to_owned(),docx::encode_docx(&d).unwrap()));
    if let Some(r)=std::env::var_os("OFFICE_PRESERVE_FIXTURES"){for e in fs::read_dir(r).unwrap(){let f=e.unwrap().path();if ext(&f)=="docx"{docs.push((f.file_stem().unwrap().to_string_lossy().into(),fs::read(&f).unwrap()));}}}
    for (name,bytes) in docs{
        let opened=docx::preserve::open(&bytes).unwrap();load_document(s.edit,&opened.document).unwrap();let setup=parts_geometry(opened.document.setup,&opened.document.parts);
        let file=keep.clone().unwrap_or_else(std::env::temp_dir).join(format!("pdf-{}-{name}.pdf",if keep.is_some(){0}else{std::process::id()}));let t=std::time::Instant::now();export_pdf(s.edit,setup,&opened.document.parts,&file).unwrap();
        let b=fs::read(&file).unwrap();let text=String::from_utf8_lossy(&b);println!("{name}: {} KB, {} fonts, {:?}",b.len()/1024,text.matches("/FontFile2").count(),t.elapsed());
        if name=="mixed"{assert!(text.contains("/FontFile2")&&text.contains("/ToUnicode"));}
        if keep.is_some(){fs::write(file.with_extension("txt"),String::from_utf16_lossy(&raw_units(s.edit).unwrap())).unwrap();}else{fs::remove_file(file).unwrap();}
    }
    s.dirty=false;DestroyWindow(h);
}}
/// Text of the document as the editor shows it.
unsafe fn seen(s:&State)->String{unsafe{String::from_utf16_lossy(&raw_units(s.edit).unwrap()).trim_end_matches('\r').to_owned()}}
unsafe fn type_at(s:&mut State,at:i32,to:i32,text:&str){unsafe{select_range(s.edit,at,to);send(s.edit,0xc2,1,wide(text).as_ptr() as isize);}}
#[test]fn native_track_changes_round_trip(){unsafe{
    let h=create(null_mut(),true,None,false);let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State;let file=std::env::temp_dir().join(format!("office-track-{}.docx",std::process::id()));
    // A document that never came from a file can be tracked too.
    type_at(&mut *p,0,-1,"First line\rSecond line\rThird line");command(h,p,Cmd::Track);assert!((*p).track,"{}",(*p).status);
    type_at(&mut *p,6,10,"paragraph");let s=&mut *p;let text=seen(s);assert_eq!(text,"First paragraph\rSecond line\rThird line");
    let at=text.find("Third").unwrap() as i32;type_at(s,at-1,at-1,"\rInserted");assert_eq!(seen(s),"First paragraph\rSecond line\rInserted\rThird line");
    let (bytes,_)=docx_output(s).unwrap();assert_eq!(s.save_note,"");fs::write(&file,&bytes).unwrap();
    let (ins,del)=docx::preserve::revisions(&bytes);assert!(ins>=2&&del>=1,"{ins} {del}");
    open_input(s,&file).unwrap();assert!(s.track,"setting restored");assert!(s.status.contains("Tracked changes"),"{}",s.status);assert_eq!(seen(s),"First paragraph\rSecond line\rInserted\rThird line");
    assert!(review::resolve_all(s,false).unwrap());assert_eq!(seen(s),"First line\rSecond line\rThird line");assert!(!review::resolve_all(s,true).unwrap());
    open_input(s,&file).unwrap();assert!(review::resolve_all(s,true).unwrap());assert_eq!(seen(s),"First paragraph\rSecond line\rInserted\rThird line");let (clean,_)=docx_output(s).unwrap();assert_eq!(docx::preserve::revisions(&clean),(0,0));
    // Turning tracking off keeps what was recorded and stops recording.
    open_input(s,&file).unwrap();let before=docx::preserve::revisions(&bytes);review::set_tracking(s,false).unwrap();type_at(s,0,0,"X");let (b,_)=docx_output(s).unwrap();assert_eq!(docx::preserve::revisions(&b),before);
    fs::remove_file(file).unwrap();s.dirty=false;DestroyWindow(h);
}}
#[test]fn native_insert_and_format_tools(){unsafe{
    let h=create(null_mut(),true,None,false);let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State;type_at(&mut *p,0,-1,"Alpha beta\rGamma");
    select_range((*p).edit,0,5);command(h,p,Cmd::Bold);command(h,p,Cmd::Painter);assert!((*p).painter.is_some());select_range((*p).edit,11,16);send((*p).edit,WM_LBUTTONUP,0,0);
    if (*p).painter.is_some(){select_range((*p).edit,11,16);assert!(review::paint(&mut *p));}
    let d=extract((*p).edit).unwrap();assert!(d.paragraphs[1].runs[0].style.bold);assert!(!d.paragraphs[0].runs[1].style.bold);
    let s=&mut *p;select_range(s.edit,0,0);review::flow(s.edit,0);review::flow(s.edit,1);assert_eq!(extract(s.edit).unwrap().paragraphs[0].keep,6);let back=docx::read_docx_reader(std::io::Cursor::new(docx::encode_docx(&extract(s.edit).unwrap()).unwrap())).unwrap();assert_eq!(back.paragraphs[0].keep,6);
    review::flow(s.edit,0);assert_eq!(extract(s.edit).unwrap().paragraphs[0].keep,2);review::flow(s.edit,2);assert_eq!(extract(s.edit).unwrap().paragraphs[0].keep,0);
    assert_eq!(review::caption(s.edit,0).unwrap(),1);assert_eq!(review::caption(s.edit,0).unwrap(),2);assert_eq!(review::caption(s.edit,1).unwrap(),1);assert!(seen(s).starts_with("Alpha beta\rFigure 1: Enter caption\rFigure 2: Enter caption\rTable 1: Enter caption\rGamma"),"{:?}",seen(s));
    select_range(s.edit,10,10);review::symbol(s.edit,0);assert!(seen(s).starts_with("Alpha beta©"));
    s.pages.clear();ensure_pages(s);let n=s.pages.len();select_range(s.edit,11,11);review::blank_page(s.edit).unwrap();s.pages.clear();ensure_pages(s);assert_eq!(s.pages.len(),n+2);
    s.dirty=false;DestroyWindow(h);
}}
/// Scripts next to each other keep their own words.
#[test]fn pdf_text_is_matched_by_script(){unsafe{
    let h=create(null_mut(),true,None,false);let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut State;let s=&mut *p;
    let lines=["தமிழ் மொழி ஆவணம்","العربية لغة جميلة","தமிழ் العربية மொழி","English العربية."];load_document(s.edit,&Document::from_text(&lines.join("\n"))).unwrap();
    let dc=GetDC(null_mut());let pages=complete_pages(s.edit,dc,s.setup).unwrap();let mut fonts=crate::pdf_text::Fonts::default();let text=String::from_utf16_lossy(&raw_units(s.edit).unwrap());
    let (_,spans)=recorded_page(s.edit,dc,s.setup,&pages[..1],&s.parts,1,1).unwrap().split(dc,1000,1400,&text,&mut fonts).unwrap();ReleaseDC(null_mut(),dc);
    for x in &spans{println!("{:?} glyphs {}",x.text,x.glyphs.len());}
    for x in spans.iter().filter(|x|!x.text.trim().is_empty()){let letters=|r:bool|x.text.chars().any(|c|c.is_alphabetic()&&crate::pdf_text::rtl(c)==r);assert!(!(letters(true)&&letters(false)),"mixed scripts in {:?}",x.text);}
    let words:Vec<String>=spans.iter().flat_map(|x|x.text.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect();for w in ["தமிழ்","ஆவணம்","العربية","لغة","جميلة","மொழி"]{assert!(words.iter().any(|x|x==w),"{w} in {words:?}");}
    s.dirty=false;DestroyWindow(h);
}}

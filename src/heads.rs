//! Headers and footers with any content. Each one is a small document of its own: it is read
//! and changed as a package made of its part, so that everything the editor can do with a
//! document works in it, and what it cannot show stays in the file.
use super::*;
use super::super::{FieldKind,page_parts::Numbering,Run};
use std::{io::Read,sync::Arc};
type Zip<'a>=ZipArchive<Cursor<&'a [u8]>>;
pub const TYPES3:[&str;3]=["default","first","even"];
/// Ids of the headers and footers in the order in which the sections name them.
pub fn ids(root:Node)->Vec<String>{let mut v:Vec<String>=vec![];for n in sects(root).into_iter().flat_map(|s|s.children()).filter(|n|slot(*n).is_some()){if let Some(id)=n.attribute((REL,"id"))&&!v.iter().any(|i|i==id){v.push(id.into());}}v}
fn slot(n:Node)->Option<usize>{let foot=match w(n)?{"headerReference"=>0,"footerReference"=>3,_=>return None};Some(foot+TYPES3.iter().position(|t|*t==n.attribute((W,"type")).unwrap_or("default"))?)}
/// The sections that are shown: not those inside of boxes, tables, deleted paragraphs or older forms.
fn sects<'a,'i>(root:Node<'a,'i>)->Vec<Node<'a,'i>>{root.descendants().filter(|n|w(*n)==Some("sectPr")&&match n.parent().and_then(|p|if w(p)==Some("body"){Some(p)}else if w(p)==Some("pPr"){p.parent()}else{None}){Some(p)=>w(p)==Some("body")||!dead_paragraph(p)&&!p.ancestors().any(|a|matches!(w(a),Some("txbxContent"|"tbl"))),None=>false}).collect()}
/// What each kind of page shows; a section without its own takes that of the one before.
pub fn slots(sect:Node)->[u16;6]{let root=sect.document().root_element();let ids=ids(root);let mut v=[0u16;6];if ids.is_empty(){return v;}for s in sects(root){if s.range().start>sect.range().start{break;}for n in s.children(){if let (Some(k),Some(id))=(slot(n),n.attribute((REL,"id"))){v[k]=ids.iter().position(|i|i==id).map_or(0,|i|i as u16+1);}}}v}
fn setups(d:&mut Document)->impl Iterator<Item=&mut super::super::PageSetup>{d.paragraphs.iter_mut().filter_map(|p|p.section.as_mut()).chain(Some(&mut d.setup))}
fn papers(d:&Document)->Vec<super::super::PageSetup>{d.paragraphs.iter().filter_map(|p|p.section).chain(Some(d.setup)).collect()}
/// The part that a relationship of the main document names.
fn target(rels:&str,id:&str)->Option<String>{let d=roxmltree::Document::parse(rels).ok()?;let r=d.root_element().children().find(|n|n.attribute("Id")==Some(id)&&n.attribute("TargetMode")!=Some("External"))?;Some(resolve_path("word/document.xml",r.attribute("Target")?))}
/// A target as the name of a part.
fn resolve_path(from:&str,to:&str)->String{if let Some(t)=to.strip_prefix('/'){return t.into();}let mut v:Vec<&str>=from.rsplit_once('/').map_or(vec![],|p|p.0.split('/').collect());for s in to.split('/'){match s{".."=>{v.pop();}"."|""=>{},s=>v.push(s)}}v.join("/")}
fn rels_of(name:&str)->String{let (a,b)=name.rsplit_once('/').unwrap_or(("",name));format!("{a}{}_rels/{b}.rels",if a.is_empty(){""}else{"/"})}
/// Read `headers and footers` of an opened package into its document. True when they cannot be shown.
pub fn attach(zip:&mut Zip,xml:&str,doc:&mut Document)->bool{
    let clear=|doc:&mut Document|setups(doc).for_each(|p|p.heads=[0;6]);let Ok(d)=roxmltree::Document::parse(xml) else{return false};let ids=ids(d.root_element());
    let even=part(zip,"word/settings.xml").ok().flatten().is_some_and(|x|roxmltree::Document::parse(&x).is_ok_and(|d|child(d.root_element(),"evenAndOddHeaders").is_some_and(super::super::bool_val)));doc.parts.even=even;
    if ids.is_empty(){return false;}
    let rels=part(zip,RELS).ok().flatten().unwrap_or_default();let names:Vec<Option<String>>=ids.iter().map(|i|target(&rels,i)).collect();
    // One line on every page, as this program writes it, can also be filled in on the panel.
    if !even&&let Ok(p)=page_parts::read(zip,xml)&&names.iter().flatten().all(|n|part(zip,n).ok().flatten().is_some_and(|x|x==page_parts::xml(&p,true)||x==page_parts::xml(&p,false))){clear(doc);doc.parts=p;return false;}
    let mut pool=vec![];for n in &names{let read=(||{let n=n.as_deref()?;let x=part(zip,n).ok()??;let (x,mark)=unmark(&x);let bytes=small(&mut |k|raw(zip,k),&x,n).ok()?;let mut d=open(&bytes).ok()?.document;d=settled(&d);d.parts.watermark=mark.map(|m|m.1).unwrap_or_default();Some(d)})();match read{Some(d)=>pool.push(Arc::new(d)),None=>{clear(doc);doc.parts=PageParts{locked:true,..Default::default()};return true;}}}
    doc.parts.pool=pool;false
}
/// The form a document has after it was shown.
pub fn settled(d:&Document)->Document{let mut c=crate::text_control::Core::default();c.load(d);c.s.document()}
fn raw(zip:&mut Zip,name:&str)->Option<Vec<u8>>{let mut f=zip.by_name(name).ok()?;if f.size()>MAX_XML.max(100*1024*1024){return None;}let mut v=vec![];f.read_to_end(&mut v).ok()?;Some(v)}
/// The drawing of a watermark and its words.
fn mark_of<'a,'i>(root:Node<'a,'i>)->Option<(Node<'a,'i>,String)>{
    let t=root.descendants().find(|n|n.tag_name().name()=="textpath"&&n.attribute("string").is_some_and(|s|!s.trim().is_empty())&&n.ancestors().any(|a|w(a)==Some("pict")))?;let run=t.ancestors().find(|a|w(*a)==Some("r"))?;
    let top=run.ancestors().skip(1).take_while(|a|matches!(w(*a),Some("sdt"|"sdtContent"))).filter(|a|w(*a)==Some("sdt")).last().filter(|s|s.descendants().filter(|n|w(*n)==Some("r")&&!n.ancestors().any(|a|w(a)==Some("sdtPr"))).count()==1).unwrap_or(run);Some((top,t.attribute("string").unwrap().trim().to_owned()))
}
/// The part without its watermark, and what was taken out.
fn unmark(xml:&str)->(String,Option<(String,String)>){let Ok(d)=roxmltree::Document::parse(xml) else{return (xml.into(),None)};match mark_of(d.root_element()){Some((n,t))=>{let r=n.range();(format!("{}{}",&xml[..r.start],&xml[r.end..]),Some((xml[r].to_owned(),t)))},None=>(xml.into(),None)}}
fn mark_run(text:&str)->String{let x=page_parts::xml(&PageParts{watermark:text.into(),..Default::default()},true);let a=x.find("<w:r>").unwrap_or(0);let b=x.find("</w:r>").map_or(0,|i|i+6);
    x[a..b].replacen("<w:pict>",r#"<w:pict xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">"#,1)}
/// Put a run at the beginning of the first paragraph.
fn put_mark(xml:&str,run:&str)->String{let Ok(d)=roxmltree::Document::parse(xml) else{return xml.into()};let Some(p)=d.root_element().descendants().find(|n|w(*n)==Some("p")) else{return xml.into()};
    let at=child(p,"pPr").map(|n|n.range().end).or_else(||p.first_child().map(|c|c.range().start));match at{Some(at)=>format!("{}{run}{}",&xml[..at],&xml[at..]),None=>{let r=p.range();let open=open_tag(&xml[r.clone()]);format!("{}{open}{run}</w:p>{}",&xml[..r.start],&xml[r.end..])}}}
/// A package whose text is that of a header or footer.
fn small(get:&mut dyn FnMut(&str)->Option<Vec<u8>>,xml:&str,name:&str)->io::Result<Vec<u8>>{
    let d=roxmltree::Document::parse(xml).map_err(invalid)?;let root=d.root_element();let tag=match w(root){Some(t@("hdr"|"ftr"))=>t,_=>return Err(invalid("Not a header"))};let whole=&xml[root.range()];if !whole.starts_with(&format!("<w:{tag}")){return Err(invalid("Unusual XML prefixes"));}
    let (head,inner)=match (root.first_child(),root.last_child()){(Some(a),Some(b))=>(&xml[root.range().start..a.range().start],&xml[a.range().start..b.range().end]),_=>(whole.split("/>").next().unwrap_or(whole).split("></").next().unwrap_or(whole),"")};let head=head.trim_end().trim_end_matches('>');
    let body=format!("<w:document{}><w:body>{inner}</w:body></w:document>",&head[3+tag.len()..]);let text=|v:Option<Vec<u8>>|v.and_then(|b|String::from_utf8(b).ok());
    let none=||r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#.to_owned();let mut rels=text(get(&rels_of(name))).unwrap_or_else(none);
    let mut files:BTreeMap<String,Vec<u8>>=BTreeMap::new();let mut todo=vec![(name.to_owned(),rels.clone())];
    while let Some((from,rels))=todo.pop(){let d=roxmltree::Document::parse(&rels).map_err(invalid)?;for r in d.root_element().children().filter(|n|n.is_element()&&n.attribute("TargetMode")!=Some("External")){let Some(t)=r.attribute("Target") else{continue};let to=resolve_path(&from,t);if files.contains_key(&to)||to==DOC{continue;}let Some(b)=get(&to) else{continue};files.insert(to.clone(),b);if let Some(x)=text(get(&rels_of(&to))){files.insert(rels_of(&to),x.clone().into_bytes());todo.push((to,x));}}}
    for n in ["word/styles.xml","word/numbering.xml"]{if let Some(b)=get(n){files.insert(n.into(),b);}}
    if let Some(m)=text(get(RELS)){let d=roxmltree::Document::parse(&m).map_err(invalid)?;if let Some(t)=d.root_element().children().find(|n|n.attribute("Type").is_some_and(|t|t.ends_with("/theme"))).and_then(|n|n.attribute("Target")){let to=resolve_path(DOC,t);if let Some(b)=get(&to){files.insert(to.clone(),b);let p=Package::prefix(&rels,"Relationships");Package::append(&mut rels,&format!(r#"<{p}Relationship Id="{THEME}" Type="{REL}/theme" Target="/{to}"/>"#));}}}
    files.insert(DOC.into(),body.into_bytes());files.insert(RELS.into(),rels.into_bytes());files.insert(TYPES.into(),get(TYPES).ok_or_else(||invalid("Missing content types"))?);
    let mut out=ZipWriter::new(Cursor::new(Vec::new()));let opt=SimpleFileOptions::default().compression_method(CompressionMethod::Stored);for (n,b) in &files{out.start_file(n.as_str(),opt).map_err(invalid)?;out.write_all(b)?;}Ok(out.finish().map_err(invalid)?.into_inner())
}
const THEME:&str="rIdRosTheme";
/// Write changed and new headers into a package whose body is finished, and let every section
/// name what it shows. `was` is the text and the document from before the changes.
pub fn dress(bytes:Vec<u8>,was:Option<(&str,&Document)>,new:&Document,track:Option<(&str,&str)>,notes:&mut Vec<String>)->io::Result<Vec<u8>>{
    let empty=vec![];let old=was.map_or(&empty,|w|&w.1.parts.pool);if old.is_empty()&&new.parts.pool.is_empty()&&was.map_or(false,|w|w.1.parts.even)==new.parts.even{return Ok(bytes);}
    let mut zip=ZipArchive::new(Cursor::new(bytes.as_slice())).map_err(invalid)?;let xml=part(&mut zip,DOC)?.ok_or_else(||invalid("Missing document body"))?;let mut pkg=Package::read(&mut zip)?;
    let known:Vec<String>=if old.is_empty(){vec![]}else{was.and_then(|w|roxmltree::Document::parse(w.0).ok().map(|d|ids(d.root_element()))).unwrap_or_default()};let papers=papers(new);
    let mut rid:HashMap<(u16,bool),String>=HashMap::new();
    let uses=|d:&Document,i:u16,foot:bool|self::papers(d).iter().any(|p|p.heads[if foot{3..6}else{0..3}].contains(&i));
    for (k,foot) in (0..new.parts.pool.len()).flat_map(|k|[(k,false),(k,true)]){let i=k as u16+1;if !uses(new,i,foot){continue;}let doc=&new.parts.pool[k];
        let own=known.get(k).zip(old.get(k)).filter(|_|was.is_some_and(|w|uses(w.1,i,foot)));if let Some((id,o))=own&&o==doc{rid.insert((i,foot),id.clone());continue;}
        // Another section may show the same part through another name.
        let place=own.and_then(|(id,_)|target(&pkg.rels,id)).filter(|t|known.iter().filter(|o|target(&pkg.rels,o).as_ref()==Some(t)).count()==1);
        let id=match (place,own){(Some(t),Some((id,o)))=>{write_part(&mut pkg,&mut zip,&t,foot,Some(o),doc,track,notes)?;id.clone()},_=>add_part(&mut pkg,&mut zip,foot,doc,notes)?};rid.insert((i,foot),id);}
    let d=roxmltree::Document::parse(&xml).map_err(invalid)?;let mut list:Vec<Option<Node>>=sects(d.root_element()).into_iter().map(Some).collect();if list.len()+1==papers.len()&&child(body_of(&d)?,"sectPr").is_none(){list.push(None);}
    let mut edits=vec![];
    if list.len()!=papers.len(){notes.push("Headers could not be matched with the sections; the sections keep the ones they had.".into());}
    else{let mut before:[Option<String>;6]=Default::default();
        for (n,p) in list.iter().zip(&papers){
            let own=|k:usize|n.and_then(|n|n.children().find(|c|slot(*c)==Some(k)).and_then(|c|c.attribute((REL,"id")).map(str::to_owned)));let want:[Option<String>;6]=std::array::from_fn(|k|rid.get(&(p.heads[k],k>=3)).cloned());
            if (0..6).any(|k|own(k).or_else(||before[k].clone())!=want[k]){
                let mut refs=String::new();for k in 0..6{if want[k]==before[k]{continue;}let id=match &want[k]{Some(i)=>i.clone(),None=>add_part(&mut pkg,&mut zip,k>=3,&Document{paragraphs:vec![Paragraph::default()],..Default::default()},notes)?};refs+=&format!(r#"<w:{}Reference xmlns:r="{REL}" w:type="{}" r:id="{id}"/>"#,if k<3{"header"}else{"footer"},TYPES3[k%3]);}
                match n{Some(n)=>{for c in n.children().filter(|c|slot(*c).is_some()){edits.push((c.range(),String::new()));}match n.first_child(){Some(c)=>{let at=c.range().start;edits.push((at..at,refs));},None=>edits.push((n.range(),format!("{}{refs}</w:sectPr>",open_tag(&xml[n.range()]))))}},
                    None=>{let at=xml.rfind("</w:body>").ok_or_else(||invalid("Missing document body"))?;edits.push((at..at,format!("<w:sectPr>{refs}</w:sectPr>")));}}
            }before=want;}}
    if !edits.is_empty(){let y=apply(&xml,edits);roxmltree::Document::parse(&y).map_err(invalid)?;pkg.changed.insert(DOC.into(),y.into_bytes());}
    if was.map_or(false,|w|w.1.parts.even)!=new.parts.even{pkg.setting("evenAndOddHeaders",new.parts.even);}if pkg.changed.is_empty(){drop(zip);return Ok(bytes);}pkg.write(&mut zip)
}
fn add_part(pkg:&mut Package,zip:&mut Zip,foot:bool,doc:&Document,notes:&mut Vec<String>)->io::Result<String>{
    let kind=if foot{"footer"}else{"header"};let tag=if foot{"ftr"}else{"hdr"};let id=pkg.add(kind,"xml",kind,format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:{tag} xmlns:w="{W}" xmlns:r="{REL}"><w:p/></w:{tag}>"#).into_bytes(),Some(&format!("{WPNS}.{kind}+xml")));
    let name=target(&pkg.rels,&id).ok_or_else(||invalid("Missing header"))?;write_part(pkg,zip,&name,foot,None,doc,None,notes)?;Ok(id)
}
/// Bring a header part from one state to another.
#[allow(clippy::too_many_arguments)]fn write_part(pkg:&mut Package,zip:&mut Zip,name:&str,foot:bool,old:Option<&Arc<Document>>,new:&Document,track:Option<(&str,&str)>,notes:&mut Vec<String>)->io::Result<()>{
    let mut get=|n:&str|pkg.changed.get(n).cloned().or_else(||raw(zip,n));let xml=get(name).and_then(|b|String::from_utf8(b).ok()).ok_or_else(||invalid("Missing header"))?;let (plain,mark)=unmark(&xml);
    let source=small(&mut get,&plain,name)?;let base=match old{Some(o)=>(**o).clone(),None=>settled(&open(&source)?.document)};let quiet=|d:&Document|Document{parts:PageParts::default(),setup:base.setup,..d.clone()};let (a,b)=(quiet(&base),quiet(new));
    let origin=Origin::new(source.clone(),a)?;let done=match track{Some((who,when)) if old.is_some()=>origin.merge_tracked(&b,who,when)?,_=>origin.merge(&b)?};notes.extend(done.warnings);
    let mut z=ZipArchive::new(Cursor::new(done.bytes.as_slice())).map_err(invalid)?;let mut before=ZipArchive::new(Cursor::new(source.as_slice())).map_err(invalid)?;
    let body=part(&mut z,DOC)?.ok_or_else(||invalid("Missing header"))?;let tag=if foot{"ftr"}else{"hdr"};let from=body.find("<w:document").ok_or_else(||invalid("Missing header"))?;let mut out=format!("<w:{tag}{}",&body[from+"<w:document".len()..]);
    if let Some(i)=out.find("<w:body>"){out.replace_range(i..i+8,"");}else if let Some(i)=out.find("<w:body/>"){out.replace_range(i..i+9,"<w:p/>");}let end=out.rfind("</w:document>").ok_or_else(||invalid("Missing header"))?;out.truncate(end);if let Some(i)=out.rfind("</w:body>"){out.truncate(i);}out+=&format!("</w:{tag}>");
    let text=&new.parts.watermark;let run=match &mark{Some((r,t)) if t==text=>Some(r.clone()),_ if text.is_empty()=>None,_=>Some(mark_run(text))};if let Some(r)=run{out=put_mark(&out,&r);}
    let out=format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n{out}");roxmltree::Document::parse(&out).map_err(invalid)?;pkg.changed.insert(name.into(),out.into_bytes());
    // Files that came along get names of their own in the large package.
    let names:Vec<String>=z.file_names().map(str::to_owned).collect();let mut moved:BTreeMap<String,String>=BTreeMap::new();
    for n in names.iter().filter(|n|!n.ends_with(".rels")&&before.by_name(n).is_err()&&n.as_str()!="word/settings.xml"){let (dir,file)=n.rsplit_once('/').unwrap_or(("",n));let mut k=1;let to=loop{let to=if k==1{n.clone()}else{format!("{dir}/h{k}{file}")};if !pkg.names.contains(&to){break to;}k+=1;};pkg.names.insert(to.clone());moved.insert(n.clone(),to);}
    let types=part(&mut z,TYPES)?.unwrap_or_default();let t=roxmltree::Document::parse(&types).map_err(invalid)?;
    for n in t.root_element().children().filter(|n|n.is_element()){match (n.attribute("PartName"),n.attribute("Extension"),n.attribute("ContentType")){
        (Some(p),_,Some(c))=>if let Some(to)=moved.get(p.trim_start_matches('/')){pkg.declare(&format!(r#"<Override PartName="/{to}" ContentType="{}"/>"#,esc(c)));}else if p=="/word/numbering.xml"&&!pkg.types.contains(p){pkg.declare(&format!(r#"<Override PartName="{p}" ContentType="{}"/>"#,esc(c)));},
        (_,Some(e),Some(c)) if !pkg.types.to_ascii_lowercase().contains(&format!("extension=\"{}\"",e.to_ascii_lowercase()))=>pkg.declare(&format!(r#"<Default Extension="{}" ContentType="{}"/>"#,esc(e),esc(c))),_=>{}}}
    let relink=|x:&str,owner:&str,drop:bool|->io::Result<String>{let d=roxmltree::Document::parse(x).map_err(invalid)?;let mut e=vec![];for r in d.root_element().children().filter(|n|n.is_element()){if drop&&(r.attribute("Id")==Some(THEME)||r.attribute("Type").is_some_and(|t|["/numbering","/styles","/settings"].iter().any(|k|t.ends_with(k)))){e.push((r.range(),String::new()));continue;}if r.attribute("TargetMode")==Some("External"){continue;}if let Some(a)=r.attribute_node("Target")&&let Some(to)=moved.get(&resolve_path(owner,a.value())){e.push((a.range_value(),format!("/{to}")));}}Ok(apply(x,e))};
    for n in &names{let data=raw(&mut z,n).unwrap_or_default();
        if n==RELS{let x=relink(&String::from_utf8_lossy(&data),DOC,true)?;let to=rels_of(name);if x.contains("Relationship ")||pkg.names.contains(&to){pkg.names.insert(to.clone());pkg.changed.insert(to,x.into_bytes());}}
        else if let Some(to)=moved.get(n){pkg.changed.insert(to.clone(),data);}
        else if let Some(owner)=n.strip_suffix(".rels").map(|v|v.replacen("_rels/","",1)){if let Some(to)=moved.get(&owner){pkg.changed.insert(rels_of(to),relink(&String::from_utf8_lossy(&data),&owner,false)?.into_bytes());}else if n!="_rels/.rels"&&raw(&mut before,n).as_ref()!=Some(&data){pkg.changed.insert(n.clone(),data);}}
        else if n!=DOC&&n!=TYPES&&n!="word/settings.xml"&&raw(&mut before,n).as_ref()!=Some(&data){if n=="word/numbering.xml"&&!pkg.rels.contains("/numbering\""){pkg.relate("numbering","numbering.xml",false);}pkg.changed.insert(n.clone(),data);}}
    if moved.contains_key("word/numbering.xml")&&!pkg.rels.contains("/numbering\""){pkg.relate("numbering","numbering.xml",false);}
    Ok(())
}
// ---- numbers of pages
/// A number as Word writes it in this form: 0 1, 1 i, 2 I, 3 a, 4 A.
pub fn figure(n:i32,form:u8)->String{
    if n<1{return n.to_string();}match form{1|2=>{let mut k=n.min(3999);let mut s=String::new();for (v,t) in [(1000,"m"),(900,"cm"),(500,"d"),(400,"cd"),(100,"c"),(90,"xc"),(50,"l"),(40,"xl"),(10,"x"),(9,"ix"),(5,"v"),(4,"iv"),(1,"i")]{while k>=v{s+=t;k-=v;}}if form==2{s.to_uppercase()}else{s}},
        3|4=>{let c=(b'a'+((n-1)%26) as u8) as char;let s=c.to_string().repeat(((n-1)/26+1).min(20) as usize);if form==4{s.to_uppercase()}else{s}},_=>n.to_string()}
}
pub const FORMS:[&str;5]=["decimal","lowerRoman","upperRoman","lowerLetter","upperLetter"];
/// What a page puts into the fields of its header and footer.
#[derive(Clone,Copy,PartialEq,Eq,Hash,Debug,Default)]pub struct Numbers{pub page:i32,pub total:i32,pub section:i32,pub form:u8}
pub fn has_numbers(d:&Document)->bool{all(d).any(|p|p.runs.iter().any(|r|r.style.field.as_ref().is_some_and(|f|f.kind==FieldKind::Number)))}
fn all(d:&Document)->impl Iterator<Item=&Paragraph>{d.paragraphs.iter().chain(d.tables.iter().flat_map(|t|&t.rows).flat_map(|r|&r.cells).flat_map(|c|&c.paragraphs))}
fn value(code:&str,n:Numbers)->Option<String>{
    let first=code.split_whitespace().next()?.to_ascii_uppercase();let own=code.split("\\*").skip(1).find_map(|t|{let t=t.trim();if t.starts_with("roman"){Some(1)}else if t.starts_with("ROMAN")||t.starts_with("Roman"){Some(2)}else if t.starts_with("alphabetic"){Some(3)}else if t.starts_with("ALPHABETIC"){Some(4)}else if t.to_ascii_lowercase().starts_with("arabic"){Some(0)}else{None}});
    Some(match first.as_str(){"PAGE"=>figure(n.page,own.unwrap_or(n.form)),"NUMPAGES"|"SECTIONPAGES"=>figure(n.total,own.unwrap_or(0)),"SECTION"=>figure(n.section,own.unwrap_or(0)),_=>return None})
}
/// The document as one page shows it.
pub fn filled(d:&Document,n:Numbers)->Document{
    let mut d=d.clone();let fix=|p:&mut Paragraph|{let mut last=None;for r in &mut p.runs{let Some(f)=r.style.field.clone().filter(|f|f.kind==FieldKind::Number) else{last=None;continue};let Some(t)=value(&f.code,n) else{continue};r.text=if last==Some(f.id){String::new()}else{t};last=Some(f.id);}p.runs.retain(|r|!r.text.is_empty());};
    d.paragraphs.iter_mut().for_each(fix);for t in &mut d.tables{for r in &mut t.rows{for c in &mut r.cells{c.paragraphs.iter_mut().for_each(fix);}}}d
}
/// A run that shows the number of the page or of all pages.
pub fn number_run(code:&str,look:&Style,id:i32)->Run{let mut style=look.clone();style.field=Some(Arc::new(super::super::Field{kind:FieldKind::Number,title:String::new(),code:code.into(),items:vec![],id,hint:false}));Run{text:"1".into(),style}}
/// One line on every page as documents of their own.
pub fn enriched(p:&PageParts)->PageParts{
    if !p.pool.is_empty()||p.locked{return p.clone();}let look=Style{size:20,..Style::default()};let align=|a|match a{page_parts::PartAlign::Left=>Align::Left,page_parts::PartAlign::Center=>Align::Center,page_parts::PartAlign::Right=>Align::Right};
    let line=|a,runs:Vec<Run>|Document{paragraphs:vec![Paragraph{align:align(a),runs:runs.into_iter().filter(|r|!r.text.is_empty()).collect(),..Paragraph::default()}],..Document::default()};let run=|t:&str|Run{text:t.into(),style:look.clone()};
    let mut head=line(p.header_align,vec![run(&p.header)]);head.parts.watermark=p.watermark.clone();let mut runs=vec![run(&p.footer)];if p.numbering!=Numbering::None{runs.push(run(if p.footer.is_empty(){"Page "}else{"  |  Page "}));runs.push(number_run("PAGE",&look,-1));if p.numbering==Numbering::PageOfTotal{runs.push(run(" of "));runs.push(number_run("NUMPAGES",&look,-2));}}
    PageParts{pool:vec![Arc::new(settled(&head)),Arc::new(settled(&line(p.footer_align,runs)))],even:p.even,..PageParts::default()}
}
/// Slots of the two documents above.
pub fn flat(p:&PageParts)->[u16;6]{[p.has_header() as u16,0,0,p.has_footer() as u16*2,0,0]}
#[cfg(test)]pub mod tests{use super::*;use super::super::super::*;
    pub static SEEN:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);pub static HIDDEN:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);pub static LINES:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
    /// Change the headers of any file and read them again.
    pub fn change(b:&[u8]){let one=std::sync::atomic::Ordering::Relaxed;let d=super::super::tests::on_screen(&open(b).unwrap().document);if d.parts.locked{HIDDEN.fetch_add(1,one);return;}if d.parts.pool.is_empty(){if d.parts.has_header()||d.parts.has_footer(){LINES.fetch_add(1,one);}return;}SEEN.fetch_add(1,one);
        let o=Origin::new(b.to_vec(),d.clone()).unwrap();let check=|n:&Document,what:&str|{let m=o.merge(n).unwrap_or_else(|e|panic!("{what}: {e}"));super::super::tests::dump(Some(b),&m.bytes);let r=open(&m.bytes).unwrap().document;assert!(!r.parts.locked,"{what}: unreadable");assert_eq!(seen(&r),seen(n),"{what}");let r=super::super::tests::on_screen(&r);assert_eq!(r.paragraphs.len(),n.paragraphs.len());};
        let mut n=d.clone();for h in &mut n.parts.pool{let mut k=(**h).clone();k.paragraphs.push(Document::from_text("Another line").paragraphs.remove(0));if let Some(r)=k.paragraphs[0].runs.iter_mut().find(|r|r.style.field.is_none()&&r.style.image.is_none()&&!r.text.contains(['⟦','⟧'])&&r.style.link.is_none()&&!r.text.contains("://")){r.text="New words ".into();}let mark=k.parts.watermark.clone();let mut k=settled(&k);k.parts.watermark=mark;*h=Arc::new(k);}check(&n,"words");
        // The last section gets one of its own, another kind of first page, and no footers.
        let mut n=d.clone();n.parts.pool.push(say("Of its own"));n.setup.heads[0]=n.parts.pool.len() as u16;n.setup.heads[3..].fill(0);n.setup.first=!n.setup.first;n.parts.even=!n.parts.even;check(&n,"sections");}
    fn say(t:&str)->Arc<Document>{Arc::new(settled(&Document::from_text(t)))}
    fn three()->Document{let mut d=Document::from_text("One\nTwo\nThree");let mut rich=Document::from_text("Bold line\nPage ");rich.paragraphs[0].runs[0].style.bold=true;let look=rich.paragraphs[1].runs[0].style.clone();rich.paragraphs[1].runs.push(number_run("PAGE",&look,-1));rich.tables.push(Table::blank(2,1,2,6000));rich.tables[0].rows[0].cells[0].paragraphs[0]=Document::from_text("In a table").paragraphs.remove(0);
        let mut head=settled(&rich);head.parts.watermark="DRAFT".into();d.parts.pool=vec![Arc::new(head),say("First page"),say("Foot"),say("Even")];d.parts.even=true;
        d.paragraphs[0].section=Some(PageSetup{heads:[1,2,4,3,0,0],first:true,number:5,form:1,up:500,..PageSetup::default()});d.paragraphs[1].section=Some(PageSetup{heads:[1,0,4,3,0,0],..PageSetup::default()});d.setup=PageSetup{heads:[0,0,4,3,0,0],..PageSetup::default()};d}
    /// Pool places may be numbered anew; what every section shows stays.
    pub fn seen(d:&Document)->Vec<(Vec<Option<String>>,bool,i32,u8,i32)>{papers(d).iter().map(|p|(p.heads.iter().map(|h|(*h>0).then(||{let h=&d.parts.pool[*h as usize-1];format!("{}|{}|{}",h.plain(),h.parts.watermark,h.tables.len())}).filter(|t|t!="||0")).collect(),p.first,p.number,p.form,p.up)).collect()}
    #[test]fn sections_have_headers_of_their_own(){
        let d=three();let b=encode_docx(&d).unwrap();if let Some(o)=std::env::var_os("OFFICE_DUMP"){std::fs::write(Path::new(&o).join("heads1.docx"),&b).unwrap();}
        let r=open(&b).unwrap();assert!(!r.hidden_parts);let r=r.document;assert_eq!(seen(&r),seen(&d));assert!(r.parts.even);assert!(r.parts.pool[0].paragraphs[0].runs[0].style.bold);let f=r.parts.pool[0].paragraphs[1].runs.last().unwrap();assert_eq!(f.style.field.as_ref().unwrap().kind,FieldKind::Number);
        // Nothing changed: the same bytes. One header changed: only its part.
        let base=settled(&r);let base=Document{setup:r.setup,parts:r.parts.clone(),..base};let o=Origin::new(b.clone(),base.clone()).unwrap();assert_eq!(o.merge(&base).unwrap().bytes,b);
        let mut n=base.clone();let mut h=(*n.parts.pool[0]).clone();h.paragraphs[0].runs[0].text="Other line".into();h.paragraphs.push(Document::from_text("Added").paragraphs.remove(0));h.parts.watermark="SAMPLE".into();n.parts.pool[0]=Arc::new(settled(&h));let mark=n.parts.pool[0].parts.watermark.clone();assert!(mark.is_empty());{let mut h=(*n.parts.pool[0]).clone();h.parts.watermark="SAMPLE".into();n.parts.pool[0]=Arc::new(h);}
        // The second section gets a header that stands alone, and the last one loses its footer.
        n.parts.pool.push(say("Alone"));let k=n.parts.pool.len() as u16;n.paragraphs[1].section.as_mut().unwrap().heads[0]=k;n.setup.heads[3]=0;n.setup.first=true;n.parts.even=false;
        let m=o.merge(&n).unwrap();assert!(m.warnings.is_empty(),"{:?}",m.warnings);if let Some(o)=std::env::var_os("OFFICE_DUMP"){std::fs::write(Path::new(&o).join("heads2.docx"),&m.bytes).unwrap();}let r=open(&m.bytes).unwrap().document;assert_eq!(seen(&r),seen(&n));assert!(!r.parts.even);
        let mut z=ZipArchive::new(Cursor::new(m.bytes.as_slice())).unwrap();let mut y=ZipArchive::new(Cursor::new(b.as_slice())).unwrap();let same=(1..5).filter(|i|{let n=format!("word/header{i}.xml");part(&mut z,&n).unwrap()==part(&mut y,&n).unwrap()}).count();assert!(same>=2,"{same} header parts are as they were");
        // Without headers at all.
        let mut e=base.clone();e.parts.pool.clear();for p in setups(&mut e){p.heads=[0;6];}let r=open(&o.merge(&e).unwrap().bytes).unwrap().document;assert!(seen(&r).iter().all(|s|s.0.iter().all(Option::is_none)));
    }
    #[test]fn pictures_go_into_headers(){
        let mut d=Document::from_text("Text");let mut h=Document::from_text("Logo ");let mut bmp=vec![b'B',b'M',0,0,0,0,0,0,0,0,54,0,0,0,40,0,0,0,8,0,0,0,8,0,0,0,1,0,24,0];bmp.resize(54,0);bmp.extend([200u8,90,30].repeat(64));let png=crate::objects::to_png(&bmp).unwrap();h.paragraphs[0].runs.push(Run{text:"\u{fffc}".into(),style:Style{image:Some(Image::new(png,1440).unwrap()),..Style::default()}});d.parts.pool=vec![Arc::new(settled(&h))];d.setup.heads=[1,0,0,1,0,0];d.paragraphs[0].runs.push(h.paragraphs[0].runs[1].clone());
        let b=encode_docx(&d).unwrap();if let Some(o)=std::env::var_os("OFFICE_DUMP"){std::fs::write(Path::new(&o).join("heads3.docx"),&b).unwrap();}let r=open(&b).unwrap();assert!(!r.hidden_parts);assert!(r.document.parts.pool.iter().all(|h|h.paragraphs[0].runs.iter().any(|r|r.style.image.is_some())));
    }
    #[test]fn figures(){assert_eq!([figure(4,1),figure(1999,2),figure(28,3),figure(3,4),figure(7,0)],["iv","MCMXCIX","bb","C","7"]);}
}

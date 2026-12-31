//! Source-preserving DOCX editing.
//!
//! The editor control understands only a subset of WordprocessingML. Rebuilding
//! a package from that subset discards themes, styles, multilevel lists,
//! sections, fields, settings and every other part. This module instead keeps
//! the original package as the authority: the editor shows a projection of it
//! (`open`), and saving applies the difference between the projection as loaded
//! and as edited to the original XML (`Origin::merge`). Constructs the editor
//! cannot show appear as ⟦labels⟧ and are written back verbatim.
use super::{esc,invalid,lists,notes,page_parts,parse_xml_parts,pictures,valid_url,Align,Document,Image,ListKind,PageParts,PageSetup,Paragraph,Row,Script,Style,Table,W,MAX_XML};
use roxmltree::Node;
use std::{collections::{BTreeMap,HashMap,HashSet},io::{self,Cursor,Read,Write},ops::Range};
use zip::{ZipArchive,ZipWriter,write::SimpleFileOptions,CompressionMethod};

const REL:&str="http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MATH:&str="http://schemas.openxmlformats.org/officeDocument/2006/math";
const MC:&str="http://schemas.openxmlformats.org/markup-compatibility/2006";
const WPNS:&str="application/vnd.openxmlformats-officedocument.wordprocessingml";
const DOC:&str="word/document.xml";
const RELS:&str="word/_rels/document.xml.rels";
const TYPES:&str="[Content_Types].xml";
const NOTE_TAGS:[(&str,&str,&str);3]=[("Footnote","footnote","footnotes"),("Endnote","endnote","endnotes"),("Comment","comment","comments")];

// ---------------------------------------------------------------- package IO

fn part(zip:&mut ZipArchive<Cursor<&[u8]>>,name:&str)->io::Result<Option<String>>{
    let mut entry=match zip.by_name(name){Ok(e)=>e,Err(zip::result::ZipError::FileNotFound)=>return Ok(None),Err(e)=>return Err(invalid(e))};
    if entry.size()>MAX_XML{return Err(invalid("Document XML exceeds the import limit"));}
    let mut s=String::new();entry.by_ref().take(MAX_XML+1).read_to_string(&mut s)?;
    if s.len() as u64>MAX_XML{return Err(invalid("Document XML too large"));}
    Ok(Some(s))
}
/// Everything outside document.xml that decides how body content is projected.
struct Ctx{images:HashMap<String,Vec<u8>>,links:HashMap<String,String>,notes:HashMap<(usize,String),Option<String>>}
impl Ctx{
    fn read(zip:&mut ZipArchive<Cursor<&[u8]>>)->io::Result<Self>{
        // Images beyond the editor limits are preserved as placeholders.
        let images=pictures::read_media(zip).unwrap_or_default();
        let mut links=HashMap::new();
        if let Some(x)=part(zip,RELS)?{
            let d=roxmltree::Document::parse(&x).map_err(invalid)?;
            for r in d.root_element().children().filter(|n|n.is_element()){
                if let (Some("External"),Some(t),Some(id),Some(url))=(r.attribute("TargetMode"),r.attribute("Type"),r.attribute("Id"),r.attribute("Target")){
                    if t==format!("{REL}/hyperlink")&&valid_url(url){links.insert(id.to_owned(),url.to_owned());}
                }
            }
        }
        let mut notes=HashMap::new();
        for (k,(_,tag,plural)) in NOTE_TAGS.iter().enumerate(){
            let Some(x)=part(zip,&format!("word/{plural}.xml"))? else{continue;};
            let d=roxmltree::Document::parse(&x).map_err(invalid)?;
            for n in d.root_element().children().filter(|n|n.has_tag_name((W,*tag))&&n.attribute((W,"type")).is_none()){
                if let Some(id)=n.attribute((W,"id")){notes.insert((k,id.to_owned()),note_text(n,k));}
            }
        }
        Ok(Self{images,links,notes})
    }
}
/// Text of a note simple enough for the inline [[Footnote: …]] notation.
fn note_text(n:Node,kind:usize)->Option<String>{
    if n.children().filter(|p|p.has_tag_name((W,"p"))).count()!=1{return None;}
    if n.descendants().any(|c|c.tag_name().namespace()==Some(W)&&matches!(c.tag_name().name(),"drawing"|"tbl"|"hyperlink"|"object"|"pict"|"br"|"tab"|"ins"|"del"|"sdt")){return None;}
    if kind==2&&n.attribute((W,"author"))!=Some("Rust Office"){return None;}
    let mut t:String=n.descendants().filter(|c|c.has_tag_name((W,"t"))).filter_map(|c|c.text()).collect();
    if kind!=2&&t.starts_with(' '){t.remove(0);}
    if t.is_empty()||t.contains("[[")||t.contains("]]")||t.len()>16000||t.chars().any(char::is_control){None}else{Some(t)}
}

// ------------------------------------------------------- content projection

enum Class{Text(String),Unit(String),Zero,Inside}
fn w<'a>(n:Node<'a,'_>)->Option<&'a str>{if n.tag_name().namespace()==Some(W){Some(n.tag_name().name())}else{None}}
fn child<'a,'i>(n:Node<'a,'i>,name:&str)->Option<Node<'a,'i>>{n.children().find(|c|c.has_tag_name((W,name)))}
fn label(kind:&str,n:Node)->String{
    let mut t=String::new();
    for c in n.descendants().filter(|c|c.is_text()&&c.parent().is_some_and(|p|p.tag_name().name()=="t")){
        if c.ancestors().any(|a|a.has_tag_name((MC,"Fallback"))){continue;}
        if !t.is_empty()&&!t.ends_with(' '){t.push(' ');}
        t.push_str(c.text().unwrap_or(""));if t.len()>400{break;}
    }
    let t=t.replace("://"," ").replace(['[',']','⟦','⟧'],"");
    let words=t.split_whitespace().collect::<Vec<_>>().join(" ");
    let short:String=words.chars().filter(|c|!c.is_control()).take(60).collect();
    if short.is_empty(){format!("⟦{kind}⟧")}else{format!("⟦{kind}: {}{}⟧",short.trim_end(),if words.chars().count()>60{"…"}else{""})}
}
fn drawing_label(n:Node)->String{
    let has=|part:&str|n.descendants().any(|d|d.tag_name().namespace().is_some_and(|s|s.contains(part)));
    let kind=if n.descendants().any(|d|w(d)==Some("txbxContent")){"Text box"}
        else if w(n)==Some("object"){"Embedded object"}else if w(n)==Some("ruby"){"Phonetic text"}
        else if has("/drawingml/2006/chart")||has("/drawing/2014/chartex"){"Chart"}else if has("/drawingml/2006/diagram"){"SmartArt"}
        else if has("/drawingml/2006/picture")||n.descendants().any(|d|d.tag_name().name()=="imagedata"){"Picture"}else{"Drawing"};
    label(kind,n)
}
/// Single definition of how an inline element is projected. Both the editor view
/// and the save-time source map use it, so the two cannot disagree.
fn classify(n:Node,in_run:bool,ctx:&Ctx)->Class{
    if n.tag_name().namespace()==Some(MATH)&&matches!(n.tag_name().name(),"oMath"|"oMathPara"){return Class::Unit(if crate::equation::read(n).is_ok(){"\u{fffc}".into()}else{label("Equation",n)});}
    if let Some(on)=nest::shown(n){return Class::Unit(if on{"\u{fffc}"}else{"⟦Table⟧"}.into());}
    if n.has_tag_name((MC,"AlternateContent"))||in_run&&w(n)==Some("drawing"){return Class::Unit(if in_run&&pictures::from_drawing(n,Some(&ctx.images)).is_ok(){"\u{fffc}".into()}else{drawing_label(n)});}
    let Some(name)=w(n) else{return Class::Zero};
    if !in_run{
        return match name{
            "r"|"ins"|"moveTo"|"hyperlink"|"smartTag"|"customXml"|"fldSimple"|"dir"|"bdo"=>Class::Inside,
            "sdt" if child(n,"sdtContent").is_some()=>Class::Inside,
            _=>Class::Zero
        };
    }
    match name{
        "t"=>Class::Text(n.text().unwrap_or("").to_owned()),
        "tab"=>Class::Unit("\t".into()),"br"|"cr"=>Class::Unit(if super::page_br(n){"\u{c}"}else{"\n"}.into()),
        "pict"|"object"|"ruby"=>Class::Unit(drawing_label(n)),
        "footnoteReference"|"endnoteReference"|"commentReference"=>{
            let k=match name{"footnoteReference"=>0,"endnoteReference"=>1,_=>2};
            match n.attribute((W,"id")).and_then(|id|ctx.notes.get(&(k,id.to_owned()))){
                Some(Some(t))=>Class::Unit(format!("[[{}: {t}]]",NOTE_TAGS[k].0)),
                _ if k==2=>Class::Zero,
                _=>Class::Unit(format!("⟦{}⟧",NOTE_TAGS[k].0))
            }
        }
        _=>Class::Zero
    }
}
fn link_url<'c>(n:Node,ctx:&'c Ctx)->Option<&'c String>{n.attribute((REL,"id")).and_then(|id|ctx.links.get(id))}

#[derive(Clone,Copy,PartialEq,Eq,Debug)]enum Kind{Para,Table,Opaque}
#[derive(Clone)]struct Block<'a,'i>{kind:Kind,node:Node<'a,'i>,label:String}
fn collect<'a,'i>(parent:Node<'a,'i>,cells:&mut usize,out:&mut Vec<Block<'a,'i>>,hidden:&mut Vec<Node<'a,'i>>){
    for n in parent.children().filter(|n|n.is_element()){
        match w(n){
            // Paragraphs and tables deleted with tracking on stay in the file, unseen.
            Some("p") if dead_paragraph(n)=>hidden.push(n),
            Some("tbl") if rows(n).is_empty()&&child(n,"tr").is_some()=>hidden.push(n),
            Some("p")=>out.push(Block{kind:Kind::Para,node:n,label:String::new()}),
            Some("tbl")=>match table_shape(n){
                // The control would merge directly adjacent tables into one.
                Some(c) if *cells+c<=4096&&!out.last().is_some_and(|b:&Block|b.kind==Kind::Table)=>{*cells+=c;out.push(Block{kind:Kind::Table,node:n,label:String::new()});}
                _=>out.push(Block{kind:Kind::Opaque,node:n,label:label("Table",n)})
            },
            Some("sdt")=>if let Some(c)=child(n,"sdtContent"){collect(c,cells,out,hidden);},
            Some("customXml"|"ins"|"moveTo")=>collect(n,cells,out,hidden),
            Some("sectPr"|"tcPr")=>{},
            Some("altChunk")=>out.push(Block{kind:Kind::Opaque,node:n,label:"⟦Imported content⟧".into()}),
            _ if n.has_tag_name((MC,"AlternateContent"))||n.tag_name().namespace()==Some(MATH)=>out.push(Block{kind:Kind::Opaque,node:n,label:drawing_label(n)}),
            _=>hidden.push(n)
        }
    }
    // A cell always shows a paragraph.
    if w(parent)==Some("tc")&&!out.iter().any(|b|b.kind==Kind::Para)&&let Some(k)=hidden.iter().rposition(|n|w(*n)==Some("p")){let n=hidden.remove(k);out.push(Block{kind:Kind::Para,node:n,label:String::new()});}
}
fn row_mark(r:Node,name:&str)->bool{child(r,"trPr").is_some_and(|p|child(p,name).is_some())}
/// Table rows that are not marked as deleted.
fn rows<'a,'i>(t:Node<'a,'i>)->Vec<Node<'a,'i>>{t.children().filter(|n|w(*n)==Some("tr")&&!row_mark(*n,"del")).collect()}
fn mark_has(p:Node,names:&[&str])->bool{child(p,"pPr").and_then(|n|child(n,"rPr")).is_some_and(|r|names.iter().any(|v|child(r,v).is_some()))}
fn visible(d:Node)->bool{d.has_tag_name((MC,"AlternateContent"))||d.tag_name().namespace()==Some(MATH)||matches!(w(d),Some("t"|"tab"|"br"|"cr"|"drawing"|"pict"|"object"|"ruby"|"footnoteReference"|"endnoteReference"|"commentReference"))&&d.parent().and_then(w)!=Some("tabs")}
fn dead_paragraph(p:Node)->bool{
    mark_has(p,&["del","moveFrom"])&&!p.descendants().any(|d|visible(d)&&!d.ancestors().take_while(|a|*a!=p).any(|a|matches!(w(a),Some("del"|"moveFrom"))))
}
/// Rich Edit drops an empty final paragraph. It stays in the file, unseen.
fn trim_swallowed(blocks:&mut Vec<Block>,displayed:usize){if blocks.len()==displayed+1&&blocks.last().is_some_and(|b|b.kind==Kind::Para&&!b.node.descendants().any(visible)){blocks.pop();}}
/// Cell count when the table is within the editable subset.
fn table_shape(t:Node)->Option<usize>{
    let mut rows=0;let mut cells=0;
    if nest::own(t).into_iter().any(|n|matches!(w(n),Some("tbl"|"gridBefore"|"gridAfter"|"hMerge"|"cellIns"|"cellDel"|"cellMerge"|"altChunk"))){return None;}
    for n in t.children().filter(|n|n.is_element()){match w(n){
        Some("tr") if row_mark(n,"del")=>{},
        Some("tr")=>{rows+=1;let mut count=0;
            for c in n.children().filter(|n|n.is_element()){match w(c){
                Some("tc")=>{count+=1;if !c.descendants().any(|p|w(p)==Some("p")){return None;}},
                Some("sdt"|"customXml")=>return None,_=>{}
            }}
            if count==0||count>32{return None;}cells+=count;
        }
        Some("sdt"|"customXml"|"ins"|"del")=>return None,_=>{}
    }}
    if rows==0||rows>200{None}else{Some(cells)}
}
fn cell_paragraphs<'a,'i>(cell:Node<'a,'i>)->Vec<Node<'a,'i>>{
    let (mut out,mut hidden,mut n)=(vec![],vec![],0);collect(cell,&mut n,&mut out,&mut hidden);out.into_iter().filter(|b|b.kind==Kind::Para).map(|b|b.node).collect()
}
fn wt(text:&str)->String{format!(r#"<w:t xml:space="preserve">{}</w:t>"#,esc(text))}
fn body_of<'a,'i>(d:&'a roxmltree::Document<'i>)->io::Result<Node<'a,'i>>{
    let root=d.root_element();if root.tag_name().namespace()==Some("http://purl.oclc.org/ooxml/wordprocessingml/main"){return Err(invalid("Strict Open XML documents are not supported yet. Save a copy as an ordinary Word document."));}if !root.has_tag_name((W,"document")){return Err(invalid("Not a WordprocessingML document"));}
    child(root,"body").ok_or_else(||invalid("Missing document body"))
}
/// Rewrite document.xml into the subset accepted by the ordinary importer.
fn view(xml:&str,ctx:&Ctx)->io::Result<(String,usize)>{
    let d=roxmltree::Document::parse(xml).map_err(invalid)?;let body=body_of(&d)?;
    let mut edits=Vec::new();let mut opaque=0;
    fn inline(n:Node,in_run:bool,ctx:&Ctx,edits:&mut Vec<(Range<usize>,String)>,opaque:&mut usize){
        for c in n.children().filter(|c|c.is_element()&&!matches!(w(*c),Some("pPr"|"rPr"|"sdtPr"|"sdtEndPr"))){
            match classify(c,in_run,ctx){
                Class::Text(_)=>{},
                Class::Unit(t) if !in_run&&t=="\u{fffc}"=>edits.push((c.range(),format!("<w:r>{}</w:r>",&c.document().input_text()[c.range()]))),
                Class::Unit(t)=>if !matches!(t.as_str(),"\t"|"\n"|"\u{c}"|"\u{fffc}"){if t.starts_with('⟦'){*opaque+=1;}edits.push((c.range(),if in_run{wt(&t)}else{format!("<w:r>{}</w:r>",wt(&t))}));},
                // Codes of fields are read; other marks are not.
                Class::Zero if in_run&&w(c)==Some("instrText")=>{},
                Class::Zero if in_run&&w(c)==Some("fldChar")=>edits.push((c.range(),format!(r#"<w:fldChar w:fldCharType="{}"/>"#,c.attribute((W,"fldCharType")).unwrap_or("begin")))),
                Class::Zero=>edits.push((c.range(),String::new())),
                Class::Inside=>{
                    let unwrap=matches!(w(c),Some("ins"|"moveTo"))||w(c)==Some("hyperlink")&&link_url(c,ctx).is_none();
                    if unwrap{match shell(c,c){Some((a,b))=>{edits.push((a,String::new()));edits.push((b,String::new()));},None=>{edits.push((c.range(),String::new()));continue;}}}
                    inline(if w(c)==Some("sdt"){child(c,"sdtContent").unwrap()}else{c},w(c)==Some("r"),ctx,edits,opaque);
                }
            }
        }
    }
    let (mut blocks,mut hidden,mut cells)=(vec![],vec![],0);collect(body,&mut cells,&mut blocks,&mut hidden);
    for n in hidden{edits.push((n.range(),String::new()));}
    for b in &blocks{match b.kind{
        Kind::Opaque=>{opaque+=1;edits.push((b.node.range(),format!("<w:p><w:r>{}</w:r></w:p>",wt(&b.label))));},
        Kind::Para=>inline(b.node,false,ctx,&mut edits,&mut opaque),
        Kind::Table=>{for r in b.node.children().filter(|n|w(*n)==Some("tr")&&row_mark(*n,"del")){edits.push((r.range(),String::new()));}for c in rows(b.node).into_iter().flat_map(|r|r.children()).filter(|n|w(*n)==Some("tc")){
            let (mut inner,mut hide,mut k)=(vec![],vec![],0);collect(c,&mut k,&mut inner,&mut hide);
            for n in hide{edits.push((n.range(),String::new()));}
            for p in inner{if p.kind==Kind::Para{inline(p.node,false,ctx,&mut edits,&mut opaque);}else{opaque+=1;edits.push((p.node.range(),String::new()));}}
        }}
    }}
    for n in body.descendants().filter(|n|nest::shown(*n)==Some(true)){edits.push((n.range(),format!(r#"<w:drawing w:nested="{}"/>"#,n.attribute((W,"nested")).unwrap_or(""))));}
    // Block-level revision wrappers and formatting-revision records.
    for n in body.descendants().filter(|n|n.is_element()){
        let Some(name)=w(n) else{continue};
        let props=n.parent().and_then(w).is_some_and(|p|p=="rPr");
        if name.ends_with("Change")||props&&matches!(name,"ins"|"del"|"moveFrom"|"moveTo"){edits.push((n.range(),String::new()));}
        else if matches!(name,"ins"|"moveTo")&&n.children().any(|c|matches!(w(c),Some("p"|"tbl"))){if let Some((a,b))=shell(n,n){edits.push((a,String::new()));edits.push((b,String::new()));}}
    }
    Ok((apply(xml,edits),opaque))
}
/// Ranges of a container's opening and closing markup around `inner`'s children.
fn shell(outer:Node,inner:Node)->Option<(Range<usize>,Range<usize>)>{
    let first=inner.children().next()?;let last=inner.last_child()?;
    Some((outer.range().start..first.range().start,last.range().end..outer.range().end))
}
/// Apply replacements. Edits nested inside an already replaced range are moot.
fn apply(xml:&str,mut edits:Vec<(Range<usize>,String)>)->String{
    edits.sort_by(|a,b|a.0.start.cmp(&b.0.start).then((a.0.start!=a.0.end).cmp(&(b.0.start!=b.0.end))).then(b.0.end.cmp(&a.0.end)));
    let mut out=String::with_capacity(xml.len()+1024);let mut at=0;
    for (r,s) in edits{if r.start<at{continue;}out.push_str(&xml[at..r.start]);out.push_str(&s);at=r.end;}
    out.push_str(&xml[at..]);out
}

#[path="heads.rs"] pub mod heads;
#[path="nest.rs"] pub mod nest;
pub struct Opened{pub document:Document,
    /// Constructs shown as labels because the editor cannot edit them.
    pub placeholders:usize,
    /// Headers or footers exist but are too complex to display.
    pub hidden_parts:bool}
/// Strict Open XML uses other namespace names and allows measurements with units.
/// Returns the ordinary (transitional) form that Word itself writes by default.
pub fn normalize(bytes:&[u8])->io::Result<std::borrow::Cow<'_,[u8]>>{
    use std::borrow::Cow;if !bytes.starts_with(b"PK"){return Ok(Cow::Borrowed(bytes));}
    let mut zip=ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;let Some(doc)=part(&mut zip,DOC)? else{return Ok(Cow::Borrowed(bytes))};
    if !doc.contains("http://purl.oclc.org/ooxml/"){return Ok(Cow::Borrowed(bytes));}
    const NAMES:&[(&str,&str)]=&[("http://purl.oclc.org/ooxml/wordprocessingml/main",W),("http://purl.oclc.org/ooxml/officeDocument/relationships",REL),("http://purl.oclc.org/ooxml/officeDocument/math",MATH),
        ("http://purl.oclc.org/ooxml/officeDocument/extendedProperties","http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"),("http://purl.oclc.org/ooxml/officeDocument/customProperties","http://schemas.openxmlformats.org/officeDocument/2006/custom-properties"),
        ("http://purl.oclc.org/ooxml/officeDocument/docPropsVTypes","http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"),("http://purl.oclc.org/ooxml/officeDocument/customXml","http://schemas.openxmlformats.org/officeDocument/2006/customXml"),("http://purl.oclc.org/ooxml/officeDocument/bibliography","http://schemas.openxmlformats.org/officeDocument/2006/bibliography"),
        ("http://purl.oclc.org/ooxml/schemaLibrary/main","http://schemas.openxmlformats.org/schemaLibrary/2006/main"),("http://purl.oclc.org/ooxml/drawingml/","http://schemas.openxmlformats.org/drawingml/2006/")];
    let mut pkg=Package::read(&mut zip)?;let names:Vec<String>=pkg.names.iter().filter(|n|n.ends_with(".xml")||n.ends_with(".rels")).cloned().collect();
    for name in names{
        let Some(x)=part(&mut zip,&name)? else{continue};if !x.contains("purl.oclc.org/ooxml"){continue;}let mut y=x;for (a,b) in NAMES{y=y.replace(a,b);}
        if name.ends_with(".xml"){y=plain_units(&y)?;}pkg.changed.insert(name,y.into_bytes());
    }
    let main=pkg.changed.get(DOC).and_then(|b|std::str::from_utf8(b).ok()).unwrap_or("").replacen(r#" w:conformance="strict""#,"",1);pkg.changed.insert(DOC.into(),main.into_bytes());
    Ok(Cow::Owned(pkg.write(&mut zip)?))
}
/// Rewrite measurements such as "12pt" or "50%" as the numbers older readers expect.
fn plain_units(xml:&str)->io::Result<String>{
    let d=roxmltree::Document::parse(xml).map_err(invalid)?;let mut edits=vec![];
    for n in d.descendants().filter(|n|n.is_element()){let element=w(n).unwrap_or("");
        for a in n.attributes(){
            let v=a.value();let split=v.len()-v.chars().rev().take_while(|c|c.is_ascii_alphabetic()||*c=='%').count();let (number,unit)=v.split_at(split);
            if unit.is_empty(){continue;}let Ok(x)=number.parse::<f64>() else{continue};
            let points=match unit{"pt"=>x,"in"=>x*72.0,"cm"=>x*72.0/2.54,"mm"=>x*72.0/25.4,"pc"|"pi"=>x*12.0,"%"=>{
                // Table widths count fiftieths of a percent, drawings thousandths.
                if a.namespace()==Some(W)&&matches!(element,"tblW"|"tcW"|"wBefore"|"wAfter"){edits.push((a.range_value(),format!("{}",(x*50.0).round())));}else if n.tag_name().namespace().is_some_and(|s|s.contains("drawingml")){edits.push((a.range_value(),format!("{}",(x*1000.0).round())));}else if element=="w"||element=="zoom"{edits.push((a.range_value(),number.to_owned()));}continue;},_=>continue};
            let value=if a.namespace()==Some(W){points*if matches!(element,"sz"|"szCs"|"kern"|"position"){2.0}else{20.0}}else if n.tag_name().namespace().is_some_and(|s|s.contains("drawingml")){points*12700.0}else{continue};
            edits.push((a.range_value(),format!("{}",value.round())));
        }
    }
    Ok(apply(xml,edits))
}
/// Import a package, projecting unsupported constructs rather than refusing them.
pub fn open(bytes:&[u8])->io::Result<Opened>{
    let normal=normalize(bytes)?;let bytes=normal.as_ref();
    if bytes.starts_with(&[0xd0,0xcf,0x11,0xe0]){return Err(invalid("This file is password-protected or in the legacy Word format, which cannot be opened directly."));}
    let mut zip=ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;
    let xml=part(&mut zip,DOC)?.ok_or_else(||invalid("Missing document body"))?;
    let ctx=Ctx::read(&mut zip)?;let styles=part(&mut zip,"word/styles.xml")?;let numbering=part(&mut zip,"word/numbering.xml")?;
    fn project(xml:&str,ctx:&Ctx,styles:Option<&str>,numbering:Option<&str>)->io::Result<(Document,usize)>{let (xml,more)=nest::opened(xml,&|x|project(x,ctx,styles,numbering))?;let (projected,n)=view(&xml,ctx)?;Ok((parse_xml_parts(&projected,styles,numbering,Some(&ctx.images),Some(&ctx.links))?,n+more))}
    let (mut document,placeholders)=project(&xml,&ctx,styles.as_deref(),numbering.as_deref())?;
    let hidden_parts=heads::attach(&mut zip,&xml,&mut document);Ok(Opened{document,placeholders,hidden_parts})
}

// ------------------------------------------------------------- source map

#[derive(Clone,Copy,PartialEq,Eq,Debug)]enum AtomKind{Text,Unit,Virtual,Zero}
#[derive(Clone,Debug)]struct Atom{kind:AtomKind,text:String,run:Option<usize>,path:Vec<usize>,range:Range<usize>,field:u8}
struct Container<'a,'i>{node:Node<'a,'i>,open:Range<usize>,close:Range<usize>}
/// Adjacent runs with one web target. The editor displays the target once after them.
struct LinkGroup{atoms:Vec<usize>,shown:Option<usize>,containers:Vec<usize>}
struct Source<'a,'i>{node:Node<'a,'i>,base:&'a Paragraph,atoms:Vec<Atom>,runs:Vec<Node<'a,'i>>,containers:Vec<Container<'a,'i>>,links:Vec<LinkGroup>,mapped:bool}
fn atoms<'a,'i>(p:Node<'a,'i>,base:&'a Paragraph,ctx:&Ctx)->Source<'a,'i>{
    let mut s=Source{node:p,base,atoms:vec![],runs:vec![],containers:vec![],links:vec![],mapped:false};
    struct Piece{text:String,url:Option<String>,atoms:Vec<usize>,path:Vec<usize>,run:usize,image:bool}
    let mut pieces:Vec<Piece>=vec![];
    fn walk<'a,'i>(n:Node<'a,'i>,path:&[usize],url:Option<&String>,ctx:&Ctx,s:&mut Source<'a,'i>,pieces:&mut Vec<Piece>){
        for c in n.children().filter(|c|c.is_element()&&!matches!(w(*c),Some("pPr"|"sdtPr"|"sdtEndPr"))){
            match classify(c,false,ctx){
                Class::Inside if w(c)==Some("r")=>{
                    let run=s.runs.len();s.runs.push(c);let mut piece=Piece{text:String::new(),url:url.cloned(),atoms:vec![],path:path.to_vec(),run,image:false};
                    for e in c.children().filter(|e|e.is_element()&&w(*e)!=Some("rPr")){
                        let field=match (w(e),e.attribute((W,"fldCharType"))){(Some("fldChar"),Some("begin"))=>1,(Some("fldChar"),Some("end"))=>3,(Some("fldChar"),_)=>2,_=>0};
                        let (kind,text)=match classify(e,true,ctx){Class::Text(t)=>(AtomKind::Text,t),Class::Unit(t)=>(AtomKind::Unit,t),_=>(AtomKind::Zero,String::new())};
                        if text=="\u{fffc}"&&kind==AtomKind::Unit{piece.image=true;}
                        if !text.is_empty(){piece.atoms.push(s.atoms.len());piece.text.push_str(&text);}
                        let kind=if text.is_empty(){AtomKind::Zero}else{kind};
                        s.atoms.push(Atom{kind,text,run:Some(run),path:path.to_vec(),range:e.range(),field});
                    }
                    if !piece.text.is_empty(){pieces.push(piece);}
                }
                Class::Inside=>{
                    let inner=if w(c)==Some("sdt"){child(c,"sdtContent").unwrap()}else{c};
                    let Some((open,close))=shell(c,inner) else{s.atoms.push(Atom{kind:AtomKind::Zero,text:String::new(),run:None,path:path.to_vec(),range:c.range(),field:0});continue;};
                    let mut next=path.to_vec();next.push(s.containers.len());s.containers.push(Container{node:c,open,close});
                    let url=if w(c)==Some("hyperlink"){link_url(c,ctx)}else{url};
                    walk(inner,&next,url,ctx,s,pieces);
                }
                Class::Unit(text)=>s.atoms.push(Atom{kind:AtomKind::Unit,text,run:None,path:path.to_vec(),range:c.range(),field:0}),
                _=>s.atoms.push(Atom{kind:AtomKind::Zero,text:String::new(),run:None,path:path.to_vec(),range:c.range(),field:0})
            }
        }
    }
    walk(p,&[],None,ctx,&mut s,&mut pieces);
    let mut inserts:Vec<(usize,Atom)>=vec![];let mut i=0;
    while i<pieces.len(){
        let Some(url)=pieces[i].url.clone().filter(|_|!pieces[i].image) else{i+=1;continue;};
        let mut j=i+1;while j<pieces.len()&&pieces[j].url.as_ref()==Some(&url)&&!pieces[j].image&&pieces[j-1].atoms.last().is_some_and(|a|*a<pieces[j].atoms[0]&&s.atoms[*a+1..pieces[j].atoms[0]].iter().all(|x|x.text.is_empty())){j+=1;}
        let text:String=pieces[i..j].iter().map(|p|p.text.as_str()).collect();let last=&pieces[j-1];
        let at=*last.atoms.last().unwrap()+1;let shift=inserts.len();
        let shown=if text!=url{inserts.push((at,Atom{kind:AtomKind::Virtual,text:format!(" {url}"),run:Some(last.run),path:last.path.clone(),range:0..0,field:0}));Some(at+shift)}else{None};
        let mut containers:Vec<usize>=pieces[i..j].iter().flat_map(|p|p.path.iter().copied()).filter(|c|w(s.containers[*c].node)==Some("hyperlink")).collect();containers.dedup();
        s.links.push(LinkGroup{atoms:pieces[i..j].iter().flat_map(|p|p.atoms.iter().map(|a|a+shift)).collect(),shown,containers});i=j;
    }
    for (at,a) in inserts.into_iter().rev(){s.atoms.insert(at,a);}
    let mut mine=s.atoms.iter().flat_map(|a|a.text.chars());let mut theirs=base.runs.iter().flat_map(|r|r.text.chars());
    s.mapped=loop{match (mine.next(),theirs.next()){(None,None)=>break true,(a,b) if a==b=>{},_=>break false}};s
}
/// Paragraph text exactly as the editor displays it.
fn shown(p:&Paragraph)->String{p.runs.iter().map(|r|r.text.as_str()).collect()}

// ------------------------------------------------------------ difference

/// Longest-common-subsequence matches (Myers), bounded for unrelated input.
fn diff(n:usize,m:usize,eq:&dyn Fn(usize,usize)->bool)->Vec<(usize,usize)>{
    let mut lo=0;while lo<n&&lo<m&&eq(lo,lo){lo+=1;}
    let mut tail=0;while tail<n-lo&&tail<m-lo&&eq(n-1-tail,m-1-tail){tail+=1;}
    let mut out:Vec<_>=(0..lo).map(|i|(i,i)).collect();
    let (a,b)=((n-lo-tail) as isize,(m-lo-tail) as isize);
    if a>0&&b>0{
        let cap=(a+b).min(2000);let off=cap+1;let mut v=vec![0isize;(2*cap+3) as usize];let mut trace:Vec<Vec<isize>>=vec![];
        'search:for d in 0..=cap{
            trace.push(v[(off-d-1).max(0) as usize..=((off+d+1) as usize).min(v.len()-1)].to_vec());
            let mut k=-d;
            while k<=d{
                let mut x=if k==-d||k!=d&&v[(off+k-1) as usize]<v[(off+k+1) as usize]{v[(off+k+1) as usize]}else{v[(off+k-1) as usize]+1};
                let mut y=x-k;
                while x<a&&y<b&&x>=0&&y>=0&&eq(lo+x as usize,lo+y as usize){x+=1;y+=1;}
                v[(off+k) as usize]=x;
                if x>=a&&y>=b{
                    let (mut x,mut y)=(a,b);let mut found=vec![];
                    for d in (0..=d).rev(){
                        let t=&trace[d as usize];let start=(off-d-1).max(0);let get=|k:isize|t[(off+k-start) as usize];
                        let k=x-y;let pk=if k==-d||k!=d&&get(k-1)<get(k+1){k+1}else{k-1};
                        let (px,py)=if d==0{(0,0)}else{let px=get(pk);(px,px-pk)};
                        while x>px&&y>py{x-=1;y-=1;found.push((lo+x as usize,lo+y as usize));}
                        x=px;y=py;
                    }
                    found.reverse();out.extend(found);break 'search;
                }
                k+=2;
            }
        }
    }
    out.extend((0..tail).rev().map(|i|(n-1-i,m-1-i)));out
}

// ------------------------------------------------------- property patching

const RPR:&[&str]=&["ins","del","moveFrom","moveTo","rStyle","rFonts","b","bCs","i","iCs","caps","smallCaps","strike","dstrike","outline","shadow","emboss","imprint","noProof","snapToGrid","vanish","webHidden","color","spacing","w","kern","position","sz","szCs","highlight","u","effect","bdr","shd","fitText","vertAlign","rtl","cs","em","lang","eastAsianLayout","specVanish","oMath"];
const PPR:&[&str]=&["pStyle","keepNext","keepLines","pageBreakBefore","framePr","widowControl","numPr","suppressLineNumbers","pBdr","shd","tabs","suppressAutoHyphens","kinsoku","wordWrap","overflowPunct","topLinePunct","autoSpaceDE","autoSpaceDN","bidi","adjustRightInd","snapToGrid","spacing","ind","contextualSpacing","mirrorIndents","suppressOverlap","jc","textDirection","textAlignment","textboxTightWrap","outlineLvl","divId","cnfStyle","rPr","sectPr","pPrChange"];
const SECT:&[&str]=&["headerReference","footerReference","footnotePr","endnotePr","type","pgSz","pgMar","paperSrc","pgBorders","lnNumType","pgNumType","cols","formProt","vAlign","noEndnote","titlePg","textDirection","bidi","rtlGutter","docGrid","printerSettings","sectPrChange"];
const TCPR:&[&str]=&["cnfStyle","tcW","gridSpan","hMerge","vMerge","tcBorders","shd","noWrap","tcMar","textDirection","tcFitText","vAlign","hideMark"];
/// Bring cell properties from one look to another; `span` is given when columns moved.
fn cell_props(p:&mut Props,old:Option<&super::Cell>,new:&super::Cell,span:Option<usize>){
    if old.is_none_or(|o|o.width!=new.width){p.put("tcW",format!(r#"<w:tcW w:w="{}" w:type="dxa"/>"#,new.width));}
    let was=old.map(|o|o.look).unwrap_or_default();let mut full=super::look_xml(&new.look,span.unwrap_or(1));if new.look.edges==15&&was.edges!=15{full.push(("tcBorders",super::borders_xml(15)));}
    for (name,changed) in [("gridSpan",span.is_some()),("vMerge",was.down!=new.look.down),("tcBorders",was.edges!=new.look.edges),("shd",was.fill!=new.look.fill),("vAlign",was.valign!=new.look.valign)]{if changed{match full.iter().find(|v|v.0==name){Some(v)=>p.put(name,v.1.clone()),None=>p.remove(name)}}}
}
/// Property container edited element by element; untouched children stay verbatim.
struct Props{order:&'static [&'static str],items:Vec<(String,String,Vec<(String,String)>)>}
impl Props{
    fn new(xml:&str,node:Option<Node>,order:&'static [&'static str])->Self{
        let items=node.into_iter().flat_map(|n|n.children()).filter(|n|n.is_element()).map(|n|(w(n).unwrap_or("?").to_owned(),xml[n.range()].to_owned(),n.attributes().filter(|a|a.namespace()==Some(W)).map(|a|(a.name().to_owned(),a.value().to_owned())).collect())).collect();
        Self{order,items}
    }
    fn rank(&self,name:&str)->usize{self.order.iter().position(|v|*v==name).unwrap_or(1000)}
    fn remove(&mut self,name:&str){self.items.retain(|i|i.0!=name);}
    fn put(&mut self,name:&str,raw:String){
        if let Some(i)=self.items.iter().position(|i|i.0==name){self.items[i].1=raw;let mut k=0;self.items.retain(|v|v.0!=name||{k+=1;k==1});return;}
        let rank=self.rank(name);let at=self.items.iter().position(|i|self.rank(&i.0)>rank).unwrap_or(self.items.len());self.items.insert(at,(name.into(),raw,vec![]));
    }
    fn val(&mut self,name:&str,v:impl std::fmt::Display){self.put(name,format!(r#"<w:{name} w:val="{v}"/>"#));}
    /// Change some attributes of an element and keep its others.
    fn attrs(&mut self,name:&str,drop:&[&str],set:&[(&str,String)]){
        let mut a=self.items.iter().find(|i|i.0==name).map(|i|i.2.clone()).unwrap_or_default();
        a.retain(|(k,_)|!drop.contains(&k.as_str())&&!set.iter().any(|(s,_)|s==k));a.extend(set.iter().map(|(k,v)|(k.to_string(),v.clone())));
        if a.is_empty(){self.remove(name);return;}
        let raw=format!("<w:{name}{}/>",a.iter().map(|(k,v)|format!(r#" w:{k}="{}""#,esc(v))).collect::<String>());
        self.put(name,raw);if let Some(i)=self.items.iter_mut().find(|i|i.0==name){i.2=a;}
    }
    fn finish(&self,tag:&str)->String{if self.items.is_empty(){String::new()}else{format!("<w:{tag}>{}</w:{tag}>",self.items.iter().map(|i|i.1.as_str()).collect::<String>())}}
}
/// `old` is the appearance the raw properties already give; None sets everything.
fn run_props(xml:&str,raw:Option<Node>,old:Option<&Style>,new:&Style)->String{
    let mut p=Props::new(xml,raw,RPR);p.remove("rPrChange");
    macro_rules! changed{($f:ident)=>{old.is_none_or(|o|o.$f!=new.$f)}}
    let f=&new.script_fonts;let of=old.map(|o|&o.script_fonts);
    if changed!(font)||of.is_none_or(|o|o.hansi!=f.hansi){p.attrs("rFonts",&["asciiTheme","hAnsiTheme"],&[("ascii",new.font.clone()),("hAnsi",f.hansi.clone().unwrap_or_else(||new.font.clone()))]);}
    if of.is_none_or(|o|o.east_asia!=f.east_asia){let set:Vec<_>=f.east_asia.iter().map(|v|("eastAsia",v.clone())).collect();p.attrs("rFonts",&["eastAsiaTheme","eastAsia"],&set);}
    if of.is_none_or(|o|o.cs!=f.cs){let set:Vec<_>=f.cs.iter().map(|v|("cs",v.clone())).collect();p.attrs("rFonts",&["cstheme","cs"],&set);}
    if of.is_none_or(|o|o.cs_size!=f.cs_size)&&let Some(v)=f.cs_size{p.val("szCs",v);}
    if changed!(bold){p.val("b",new.bold as u8);}
    if changed!(italic){p.val("i",new.italic as u8);}
    if changed!(strike){p.val("strike",new.strike as u8);if !new.strike{p.remove("dstrike");}}
    if changed!(underline){p.val("u",if new.underline{"single"}else{"none"});}
    if changed!(size){p.val("sz",new.size);}
    if changed!(color){p.val("color",format!("{:06X}",new.color));}
    if changed!(background){p.remove("highlight");let fill=new.background.map(|b|format!("{:06X}",b&0xffffff)).unwrap_or_else(||"auto".into());p.put("shd",format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>"#));}
    if changed!(script){p.val("vertAlign",match new.script{Script::Normal=>"baseline",Script::Super=>"superscript",Script::Sub=>"subscript"});}
    p.finish("rPr")
}
fn same_look(a:&Style,b:&Style)->bool{
    a.bold==b.bold&&a.italic==b.italic&&a.underline==b.underline&&a.strike==b.strike&&a.background==b.background&&a.script==b.script&&a.size==b.size&&a.font==b.font&&a.script_fonts==b.script_fonts&&a.color==b.color
}

// ------------------------------------------------------------------ merge

/// The package an open document came from, and what the editor showed for it.
#[derive(Clone)]pub struct Origin{bytes:Vec<u8>,baseline:Document}
pub struct Merged{pub bytes:Vec<u8>,
    /// Original content that this edit could not carry over.
    pub warnings:Vec<String>}
enum Item<'a>{P(&'a Paragraph),T(&'a Table)}
fn flat(d:&Document)->Vec<Item<'_>>{
    let mut out=vec![];for i in 0..=d.paragraphs.len(){out.extend(d.tables.iter().filter(|t|t.at==i).map(Item::T));if let Some(p)=d.paragraphs.get(i){out.push(Item::P(p));}}out
}
fn same(a:&Item,b:&Item)->bool{match (a,b){(Item::P(a),Item::P(b))=>a==b,(Item::T(a),Item::T(b))=>a.rows==b.rows,_=>false}}
/// Compare a table's shape with its source so that cells can be addressed by index.
fn table_matches(t:&Table,n:Node)->bool{
    let rows=rows(n);
    rows.len()==t.rows.len()&&rows.iter().zip(&t.rows).all(|(r,m)|{let cells:Vec<_>=r.children().filter(|c|w(*c)==Some("tc")).collect();cells.len()==m.cells.len()&&cells.iter().zip(&m.cells).all(|(c,m)|cell_paragraphs(*c).len()==m.paragraphs.len())})
}
/// Every paragraph of text in order, with table structure, as displayed.
fn outline(d:&Document)->Vec<String>{
    flat(d).iter().flat_map(|i|match i{Item::P(p)=>vec![shown(p)],Item::T(t)=>t.rows.iter().flat_map(|r|std::iter::once("<row>".to_owned()).chain(r.cells.iter().flat_map(|c|std::iter::once("<cell>".to_owned()).chain(nest::apart(&c.paragraphs))))).collect()}).collect()
}
fn source_outline(bytes:&[u8])->io::Result<Vec<String>>{
    let mut zip=ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;let xml=nest::main_part(&mut zip)?;let ctx=Ctx::read(&mut zip)?;
    let d=roxmltree::Document::parse(&xml).map_err(invalid)?;let (mut blocks,mut hidden,mut cells)=(vec![],vec![],0);collect(body_of(&d)?,&mut cells,&mut blocks,&mut hidden);
    let empty=Paragraph::default();let text=|p|atoms(p,&empty,&ctx).atoms.iter().map(|a|a.text.as_str()).collect::<String>();let mut out=vec![];
    for b in blocks{match b.kind{Kind::Opaque=>out.push(b.label),Kind::Para=>out.push(text(b.node)),Kind::Table=>for r in rows(b.node){out.push("<row>".into());for c in r.children().filter(|n|w(*n)==Some("tc")){out.push("<cell>".into());out.extend(cell_paragraphs(c).into_iter().map(text));}}}}
    Ok(out)
}

impl Origin{
    /// `baseline` must be extracted from the editor immediately after loading.
    /// Fails when the control did not reproduce the projected block structure.
    pub fn new(bytes:Vec<u8>,baseline:Document)->io::Result<Self>{
        let mut zip=ZipArchive::new(Cursor::new(bytes.as_slice())).map_err(invalid)?;let xml=nest::main_part(&mut zip)?;
        let d=roxmltree::Document::parse(&xml).map_err(invalid)?;let root=d.root_element();
        if root.lookup_prefix(W)!=Some("w")||!xml[root.range()].starts_with("<w:document"){return Err(invalid("Unusual XML prefixes; source preservation unavailable"));}
        let (mut blocks,mut hidden,mut cells)=(vec![],vec![],0);collect(body_of(&d)?,&mut cells,&mut blocks,&mut hidden);let items=flat(&baseline);
        trim_swallowed(&mut blocks,items.len());
        let extra=items.len().checked_sub(blocks.len()).ok_or_else(||invalid(format!("Document structure changed while loading: {} displayed, {} stored blocks",items.len(),blocks.len())))?;
        let fits=items.iter().zip(&blocks).all(|(i,b)|match i{Item::P(p)=>b.kind==Kind::Para||b.kind==Kind::Opaque&&shown(p)==b.label,Item::T(t)=>b.kind==Kind::Table&&table_matches(t,b.node)});
        if !fits||extra>1||items[blocks.len()..].iter().any(|i|!matches!(i,Item::P(p) if p.runs.is_empty())){let at=items.iter().zip(&blocks).position(|(i,b)|matches!(i,Item::T(_))!=(b.kind==Kind::Table));return Err(invalid(format!("Document structure changed while loading: {} displayed, {} stored blocks, first difference {at:?}",items.len(),blocks.len())));}
        drop(d);drop(zip);Ok(Self{bytes,baseline})
    }
    /// Apply the edits made since loading to the original package.
    pub fn merge(&self,new:&Document)->io::Result<Merged>{self.merge_as(new,None)}
    /// Record the edits as tracked insertions, deletions and formatting changes.
    pub fn merge_tracked(&self,new:&Document,author:&str,date:&str)->io::Result<Merged>{
        match self.merge_as(new,Some(format!(r#"w:id="{REVISION}" w:author="{}" w:date="{date}""#,esc(author)))){
            Ok(m)=>Ok(m),
            Err(e)=>{let mut m=self.merge_as(new,None)?;m.warnings.insert(0,format!("These changes could not be tracked; they were saved as ordinary edits ({e})."));Ok(m)}
        }
    }
    fn merge_as(&self,new:&Document,track:Option<String>)->io::Result<Merged>{
        let who=track.as_deref().and_then(|t|{let cut=|k:&str|t.split(k).nth(1)?.split('"').next().map(str::to_owned);Some((cut("w:author=\"")?,cut("w:date=\"")?))});let mut m=self.merge_body(new,track)?;if *new==self.baseline{return Ok(m);}
        let mut zip=ZipArchive::new(Cursor::new(self.bytes.as_slice())).map_err(invalid)?;let xml=part(&mut zip,DOC)?.unwrap_or_default();m.bytes=heads::dress(m.bytes,Some((&xml,&self.baseline)),new,who.as_ref().map(|w|(w.0.as_str(),w.1.as_str())),&mut m.warnings)?;Ok(m)
    }
    fn merge_body(&self,new:&Document,track:Option<String>)->io::Result<Merged>{
        new.parts.validate()?;
        if *new==self.baseline{return Ok(Merged{bytes:self.bytes.clone(),warnings:vec![]});}
        let mut zip=ZipArchive::new(Cursor::new(self.bytes.as_slice())).map_err(invalid)?;let plain=part(&mut zip,DOC)?.ok_or_else(||invalid("Missing document body"))?;let xml=nest::again(&plain)?;let ctx=Ctx::read(&mut zip)?;
        let d=roxmltree::Document::parse(&xml).map_err(invalid)?;let body=body_of(&d)?;
        let tracked=track.is_some();let mut m=Merger{track,untrackable:false,xml:&xml,ctx:&ctx,pkg:Package::read(&mut zip)?,edits:vec![],warnings:vec![],headings:HashMap::new(),lists:HashMap::new(),plan:lists::plan(new),looks:HashMap::new(),known:HashMap::new(),next_id:d.descendants().filter(|n|n.tag_name().name()=="docPr").filter_map(|n|n.attribute("id")?.parse::<usize>().ok()).max().unwrap_or(0).min(1_000_000_000)+1};
        if let Some(x)=m.original("word/numbering.xml")&&let Ok(d)=roxmltree::Document::parse(&x){m.known=lists::read(d.root_element());}m.load_headings();m.body(body,&self.baseline,new);m.section(body,&self.baseline,new);
        if m.untrackable{return Err(invalid("Changes cannot be tracked here"));}
        let result=apply(&xml,std::mem::take(&mut m.edits));let result=if result.contains("w:nested=\""){nest::unwrap(number_revisions(&xml,result)?)?}else{result};let result=tidy(&plain,number_revisions(&plain,result)?)?;
        if tracked{m.pkg.track_setting(true);}
        m.pkg.changed.insert(DOC.into(),result.into_bytes());let bytes=m.pkg.write(&mut zip)?;
        // Never hand back a package whose text differs from what is on screen.
        let mut want=outline(new);let mut got=source_outline(&bytes)?;
        let (a,b)=(want.len(),got.len());if a==b+1&&want.last().is_some_and(String::is_empty){want.pop();}else if b==a+1&&got.last().is_some_and(String::is_empty){got.pop();}
        if want!=got{let at=want.iter().zip(&got).position(|(a,b)|a!=b).unwrap_or(want.len().min(got.len()));return Err(invalid(format!("Preserving save did not reproduce the edited text (block {at}: {:?} / {:?})",want.get(at),got.get(at))));}
        Ok(Merged{bytes,warnings:m.warnings})
    }
}
/// Stands in for a revision number until the whole document is known.
const REVISION:&str="\u{1}";
#[derive(Default)]struct Package{changed:BTreeMap<String,Vec<u8>>,
    /// Original text of parts an edit may need to extend.
    base:HashMap<&'static str,String>,rels:String,types:String,names:HashSet<String>}
impl Package{
    fn read(zip:&mut ZipArchive<Cursor<&[u8]>>)->io::Result<Self>{
        let rels=part(zip,RELS)?.unwrap_or_else(||r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#.into());
        let mut base=HashMap::new();for name in ["word/styles.xml","word/numbering.xml","word/footnotes.xml","word/endnotes.xml","word/comments.xml","word/settings.xml"]{if let Some(x)=part(zip,name)?{base.insert(name,x);}}
        Ok(Self{changed:BTreeMap::new(),base,rels,types:part(zip,TYPES)?.ok_or_else(||invalid("Missing content types"))?,names:zip.file_names().map(str::to_owned).collect()})
    }
    fn append(xml:&mut String,item:&str){
        let root=xml.rfind("</").filter(|_|!xml.trim_end().ends_with("/>"));
        if let Some(at)=root{xml.insert_str(at,item);}else if let Some(at)=xml.rfind("/>"){let name=xml[xml.rfind('<').unwrap()+1..].split([' ','/','>']).next().unwrap_or("").to_owned();xml.replace_range(at..,&format!(">{item}</{name}>"));}
    }
    fn prefix(xml:&str,name:&str)->String{let d=roxmltree::Document::parse(xml).ok();d.and_then(|d|{let r=d.root_element().range();let tag=xml[r.start+1..].split([' ','>','/']).next()?.to_owned();tag.strip_suffix(name).map(str::to_owned)}).unwrap_or_default()}
    fn relate(&mut self,kind:&str,target:&str,external:bool)->String{
        let mut n=1;while self.rels.contains(&format!("\"rIdRos{n}\"")){n+=1;}let id=format!("rIdRos{n}");let p=Self::prefix(&self.rels,"Relationships");
        let item=format!(r#"<{p}Relationship Id="{id}" Type="{REL}/{kind}" Target="{}"{}/>"#,esc(target),if external{r#" TargetMode="External""#}else{""});
        Self::append(&mut self.rels,&item);self.changed.insert(RELS.into(),self.rels.clone().into_bytes());id
    }
    fn declare(&mut self,item:&str){let p=Self::prefix(&self.types,"Types");let item=item.replacen('<',&format!("<{p}"),1);Self::append(&mut self.types,&item);self.changed.insert(TYPES.into(),self.types.clone().into_bytes());}
    /// Add a part under an unused name and return its relationship ID.
    fn add(&mut self,stem:&str,extension:&str,kind:&str,data:Vec<u8>,content:Option<&str>)->String{
        let mut n=1;let name=loop{let name=format!("{stem}{n}.{extension}");if !self.names.contains(&format!("word/{name}")){break name;}n+=1;};
        self.names.insert(format!("word/{name}"));self.changed.insert(format!("word/{name}"),data);
        match content{Some(c)=>self.declare(&format!(r#"<Override PartName="/word/{name}" ContentType="{c}"/>"#)),None=>if !self.types.to_ascii_lowercase().contains(&format!("extension=\"{extension}\"")){self.declare(&format!(r#"<Default Extension="{extension}" ContentType="image/{extension}"/>"#));}}
        self.relate(kind,&name,false)
    }
    fn track_setting(&mut self,on:bool){self.setting("trackRevisions",on);}
    /// Switch something in the settings of the document.
    fn setting(&mut self,what:&str,on:bool){
        let name="word/settings.xml";
        if self.text(name).is_none()&&on&&!self.names.contains(name){
            self.names.insert(name.into());self.changed.insert(name.into(),format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:settings xmlns:w="{W}"><w:{what}/></w:settings>"#).into_bytes());
            // Some packages still declare or link a settings part that is missing.
            if !self.types.contains("\"/word/settings.xml\""){self.declare(&format!(r#"<Override PartName="/word/settings.xml" ContentType="{WPNS}.settings+xml"/>"#));}
            if !self.rels.contains("\"settings.xml\"")&&!self.rels.contains("\"/word/settings.xml\""){self.relate("settings","settings.xml",false);}return;
        }
        let Some(x)=self.text(name) else{return};let Ok(d)=roxmltree::Document::parse(&x) else{return};let root=d.root_element();
        if root.lookup_prefix(W)!=Some("w"){return;}let have=child(root,what);if have.is_some_and(super::bool_val)==on{return;}
        const BEFORE:&[&str]=&["writeProtection","view","zoom","removePersonalInformation","removeDateAndTime","doNotDisplayPageBoundaries","displayBackgroundShape","printPostScriptOverText","printFractionalCharacterWidth","printFormsData","embedTrueTypeFonts","embedSystemFonts","saveSubsetFonts","saveFormsData","mirrorMargins","alignBordersAndEdges","bordersDoNotSurroundHeader","bordersDoNotSurroundFooter","gutterAtTop","hideSpellingErrors","hideGrammaticalErrors","activeWritingStyle","proofState","formsDesign","attachedTemplate","linkStyles","stylePaneFormatFilter","stylePaneSortMethod","documentType","mailMerge","revisionView"];
        const LATER:&[&str]=&["trackRevisions","doNotTrackMoves","doNotTrackFormatting","documentProtection","autoFormatOverride","styleLockTheme","styleLockQFSet","defaultTabStop","autoHyphenation","consecutiveHyphenLimit","hyphenationZone","doNotHyphenateCaps","showEnvelope","summaryLength","clickAndTypeStyle","defaultTableStyle"];
        let edit=match have{Some(n)=>(n.range(),if on{format!("<w:{what}/>")}else{String::new()}),None=>{
            let kids:Vec<_>=root.children().filter(|n|n.is_element()).collect();let Some(first)=kids.first() else{return};
            let at=kids.iter().rfind(|n|w(**n).is_some_and(|v|BEFORE.contains(&v)||what!="trackRevisions"&&LATER.contains(&v))).map_or(first.range().start,|n|n.range().end);(at..at,format!("<w:{what}/>"))}};
        let y=apply(&x,vec![edit]);self.changed.insert(name.into(),y.into_bytes());
    }
    fn text(&self,zip:&str)->Option<String>{self.changed.get(zip).and_then(|b|String::from_utf8(b.clone()).ok()).or_else(||self.base.get(zip).cloned())}
    fn write(mut self,zip:&mut ZipArchive<Cursor<&[u8]>>)->io::Result<Vec<u8>>{
        let mut out=ZipWriter::new(Cursor::new(Vec::new()));let opt=SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for i in 0..zip.len(){
            let f=zip.by_index_raw(i).map_err(invalid)?;let name=f.name().to_owned();
            if let Some(data)=self.changed.remove(&name){drop(f);out.start_file(name,opt).map_err(invalid)?;out.write_all(&data)?;}else{out.raw_copy_file(f).map_err(invalid)?;}
        }
        for (name,data) in &self.changed{out.start_file(name.as_str(),opt).map_err(invalid)?;out.write_all(data)?;}
        Ok(out.finish().map_err(invalid)?.into_inner())
    }
}
struct Merger<'x>{
    /// Revision attributes when edits are recorded as tracked changes.
    track:Option<String>,untrackable:bool,xml:&'x str,ctx:&'x Ctx,pkg:Package,edits:Vec<(Range<usize>,String)>,warnings:Vec<String>,headings:HashMap<u8,String>,lists:HashMap<usize,usize>,plan:lists::Plan,looks:HashMap<String,Option<Paragraph>>,known:HashMap<String,std::sync::Arc<lists::ListDef>>,next_id:usize}
const NONE:usize=usize::MAX;
#[derive(Clone)]struct Unit<'s>{ch:char,para:usize,atom:usize,style:Option<&'s Style>}

impl<'x> Merger<'x>{
    fn original(&self,name:&str)->Option<String>{self.pkg.text(name)}
    fn load_headings(&mut self){
        let Some(x)=self.original("word/styles.xml") else{return};let Ok(d)=roxmltree::Document::parse(&x) else{return};
        for s in d.root_element().children().filter(|n|w(*n)==Some("style")&&n.attribute((W,"type"))==Some("paragraph")){
            let name=child(s,"name").and_then(|n|n.attribute((W,"val"))).unwrap_or("").to_ascii_lowercase();
            if let (Some(n),Some(id))=(name.strip_prefix("heading ").and_then(|n|n.parse::<u8>().ok()),s.attribute((W,"styleId"))){self.headings.entry(n).or_insert(id.to_owned());}
        }
    }
    /// A paragraph, table row or table with everything in it marked as deleted.
    fn delete_markup(&mut self,node:Node<'x,'x>)->String{
        let xml=self.xml;let a=self.track.clone().unwrap_or_default();let base=node.range().start;let mut edits:Vec<(Range<usize>,String)>=vec![];
        let mut put=|r:Range<usize>,s:String|edits.push((r.start-base..r.end-base,s));
        if !matches!(w(node),Some("p"|"tr"|"tbl")){self.warn("An element was removed without tracking.");return String::new();}
        let boxed=|n:Node|n.ancestors().skip(1).take_while(|x|*x!=node).any(|x|w(x)==Some("r"));
        for n in node.descendants().filter(|n|n.is_element()&&!boxed(*n)){match w(n){
            Some("p")=>{
                let props=child(n,"pPr");let mut m=Props::new(xml,props.and_then(|p|child(p,"rPr")),RPR);
                if !m.items.iter().any(|i|i.0=="del"){m.put("del",format!("<w:del {a}/>"));}let s=m.finish("rPr");
                match props{Some(p)=>match child(p,"rPr"){Some(r)=>put(r.range(),s),None=>{let mut q=Props::new(xml,Some(p),PPR);q.put("rPr",s);put(p.range(),q.finish("pPr"));}},
                    None=>{let tag=open_tag(&xml[n.range()]);match n.first_child(){Some(c)=>{let at=c.range().start;put(at..at,format!("<w:pPr>{s}</w:pPr>"));},None=>put(n.range(),format!("{tag}<w:pPr>{s}</w:pPr></w:p>"))}}}
            }
            Some("tr")=>{let props=child(n,"trPr");if row_mark(n,"del"){continue;}let mut t=Props::new(xml,props,&[]);let change=t.items.iter().position(|i|i.0=="trPrChange");let at=change.unwrap_or(t.items.len());t.items.insert(at,("del".into(),format!("<w:del {a}/>"),vec![]));let s=t.finish("trPr");
                match props{Some(p)=>put(p.range(),s),None=>{let at=n.children().find(|c|c.is_element()&&w(*c)!=Some("tblPrEx")).map(|c|c.range().start);if let Some(at)=at{put(at..at,s);}}}}
            Some("r") if !n.ancestors().take_while(|x|*x!=node).any(|x|matches!(w(x),Some("del"|"moveFrom")))=>{
                let r=n.range();put(r.start..r.start,format!("<w:del {a}>"));
                for c in n.children().filter(|c|matches!(w(*c),Some("t"|"instrText"))){put(c.range(),deleted_text(&xml[c.range()]));}
                put(r.end..r.end,"</w:del>".into());
            }
            // Equations and drawings that sit beside runs.
            None if (n.tag_name().namespace()==Some(MATH)&&matches!(n.tag_name().name(),"oMath"|"oMathPara")||n.has_tag_name((MC,"AlternateContent")))&&!n.ancestors().skip(1).take_while(|x|*x!=node).any(|x|x.tag_name().namespace()==Some(MATH)||matches!(w(x),Some("del"|"moveFrom")))=>{
                let r=n.range();put(r.start..r.start,format!("<w:del {a}>"));put(r.end..r.end,"</w:del>".into());
            }
            _=>{}
        }}
        apply(&xml[node.range()],edits)
    }
    fn warn(&mut self,s:&str){if !self.warnings.iter().any(|w|w==s){self.warnings.push(s.into());}}

    // ---- blocks
    fn body(&mut self,body:Node<'x,'x>,old:&'x Document,new:&'x Document){
        let (mut blocks,mut hidden,mut cells)=(vec![],vec![],0);collect(body,&mut cells,&mut blocks,&mut hidden);
        let mut a=flat(old);trim_swallowed(&mut blocks,a.len());a.truncate(blocks.len());let b=flat(new);
        let mut anchors=diff(a.len(),b.len(),&|i,j|same(&a[i],&b[j]));anchors.push((a.len(),b.len()));
        let (mut i,mut j)=(0,0);
        for (ni,nj) in anchors{
            if ni>i||nj>j{self.gap(&blocks,&a,&b,i..ni,j..nj,body);}
            i=ni+1;j=nj+1;
        }
    }
    fn gap(&mut self,blocks:&[Block<'x,'x>],a:&[Item<'x>],b:&[Item<'x>],old:Range<usize>,new:Range<usize>,body:Node<'x,'x>){
        // Tables and opaque blocks pair with their edited counterpart in order.
        let mut pairs=vec![];let mut from=new.start;
        let old_tables=old.clone().filter(|i|matches!(a[*i],Item::T(_))).count();let new_tables=new.clone().filter(|j|matches!(b[*j],Item::T(_))).count();
        for i in old.clone(){
            let hit=(from..new.end).find(|&j|match (&a[i],&b[j]){
                (Item::T(x),Item::T(y))=>old_tables==new_tables||similar(x,y),
                (Item::P(_),Item::P(q))=>blocks[i].kind==Kind::Opaque&&shown(q)==blocks[i].label,_=>false});
            if let Some(j)=hit{pairs.push((i,j));from=j+1;}else if blocks[i].kind==Kind::Opaque{self.warn("A preserved element was removed because its label was edited or deleted.");}
        }
        pairs.push((old.end,new.end));let (mut i,mut j)=(old.start,new.start);
        for (pi,pj) in pairs{
            let olds:Vec<usize>=(i..pi).collect();
            let place=olds.first().map(|k|blocks[*k].node.range().start).or_else(||i.checked_sub(1).and_then(|k|blocks.get(k)).map(|b|b.node.range().end)).or_else(||blocks.get(i).map(|b|b.node.range().start)).unwrap_or_else(||child(body,"sectPr").map(|n|n.range().start).unwrap_or_else(||body.range().end-"</w:body>".len()));
            // Inheritance for wholly new paragraphs: the previous, else the next one.
            let near=(0..i).rev().take(3).chain(i..blocks.len()).find(|k|blocks[*k].kind==Kind::Para).and_then(|k|match a[k]{Item::P(p)=>Some((blocks[k].node,p)),_=>None});
            // A tracked rewrite covers one uninterrupted run of paragraphs, so rejecting it restores the order.
            let tracked=self.track.is_some();let run:Vec<usize>=if tracked{olds.iter().copied().skip_while(|k|blocks[*k].kind!=Kind::Para).take_while(|k|blocks[*k].kind==Kind::Para).collect()}else{olds.clone()};
            let mut out=String::new();let mut k=j;let sources:Vec<_>=run.iter().filter(|k|blocks[**k].kind==Kind::Para).filter_map(|k|match a[*k]{Item::P(p)=>Some((blocks[*k].node,p)),_=>None}).collect();
            let mut pending=Some(sources);
            while k<pj{
                match b[k]{
                    Item::T(t)=>{out.push_str(&self.new_table(t));k+=1;},
                    Item::P(_)=>{let start=k;while k<pj&&matches!(b[k],Item::P(_)){k+=1;}let news:Vec<_>=b[start..k].iter().filter_map(|i|if let Item::P(p)=i{Some(*p)}else{None}).collect();out.push_str(&self.paragraphs(&pending.take().unwrap_or_default(),&news,near));}
                }
            }
            if tracked{if let Some(gone)=pending.take(){for (n,_) in &gone{out.push_str(&self.delete_markup(*n));}}}
            for k in &olds{let s=if tracked&&!run.contains(k){self.delete_markup(blocks[*k].node)}else{String::new()};self.edits.push((blocks[*k].node.range(),s));}
            if tracked&&run.is_empty()&&!olds.is_empty()&&!out.is_empty(){out.insert_str(0,&self.delete_markup(blocks[olds[0]].node));}
            if !out.is_empty(){if let Some(k)=run.first().or(olds.first()){let r=blocks[*k].node.range();self.edits.retain(|e|e.0!=r);self.edits.push((r,out));}else{self.edits.push((place..place,out));}}
            if pi<old.end{if let (Item::T(x),Item::T(y))=(&a[pi],&b[pj]){self.table(blocks[pi].node,x,y);}}
            i=pi+1;j=pj+1;
        }
    }

    // ---- tables
    fn table(&mut self,node:Node<'x,'x>,old:&'x Table,new:&'x Table){
        let rows=rows(node);
        // Columns that moved need a new grid, and every cell its place in it.
        let widths=|t:&Table|t.rows.iter().map(|r|r.cells.iter().map(|c|c.width).collect::<Vec<_>>()).collect::<std::collections::BTreeSet<_>>();let (grid,all)=super::table_grid(new);let spans=(widths(old)!=widths(new)||old.rows.len()!=new.rows.len()&&widths(old).len()>1).then_some(all);let span=|k:usize,c:usize|spans.as_ref().map(|s|s[k][c]);
        let mut pairs:Vec<(usize,usize)>=vec![];let (mut i,mut j)=(0,0);
        let mut anchors=diff(old.rows.len(),new.rows.len(),&|i,j|old.rows[i]==new.rows[j]);anchors.push((old.rows.len(),new.rows.len()));
        for (ni,nj) in anchors{
            if ni-i==nj-j{pairs.extend((i..ni).zip(j..nj));}else{
                let mut from=j;for r in i..ni{if let Some(k)=(from..nj).find(|k|row_similar(&old.rows[r],&new.rows[*k])){pairs.push((r,k));from=k+1;}}
            }
            if ni<old.rows.len(){pairs.push((ni,nj));}i=ni+1;j=nj+1;
        }
        for (r,n) in rows.iter().enumerate(){if !pairs.iter().any(|p|p.0==r){let s=if self.track.is_some(){self.delete_markup(*n)}else{String::new()};self.edits.push((n.range(),s));}}
        for (r,k) in &pairs{if old.rows[*r]!=new.rows[*k]{self.row(rows[*r],&old.rows[*r],&new.rows[*k],spans.as_ref().map(|s|s[*k].as_slice()));}}
        for k in 0..new.rows.len(){
            if pairs.iter().any(|p|p.1==k){continue;}
            // A new row takes its row and cell properties from its neighbour.
            let before=pairs.iter().filter(|p|p.1<k).max_by_key(|p|p.1);let after=pairs.iter().filter(|p|p.1>k).min_by_key(|p|p.1);
            let model=before.or(after).map(|p|p.0).unwrap_or(0);let place=match (before,after){(Some(p),_)=>rows[p.0].range().end,(_,Some(p))=>rows[p.0].range().start,_=>rows[0].range().end};
            let cells:Vec<_>=rows[model].children().filter(|n|w(*n)==Some("tc")).collect();
            let mut s=String::from("<w:tr>");
            let mut t=Props::new(self.xml,child(rows[model],"trPr"),&[]);for v in ["tblHeader","ins","del","trPrChange"]{t.remove(v);}if new.rows[k].head{t.put("tblHeader","<w:tblHeader/>".into());}if let Some(a)=&self.track{t.put("ins",format!("<w:ins {a}/>"));}s.push_str(&t.finish("trPr"));
            for (c,cell) in new.rows[k].cells.iter().enumerate(){
                let at=c.min(cells.len()-1);let near=cell_paragraphs(cells[at]).first().copied().and_then(|n|old.rows[model].cells[at].paragraphs.first().map(|p|(n,p)));
                s.push_str(&self.new_cell(Some((cells[at],&old.rows[model].cells[at])),cell,near,span(k,c)));
            }
            s.push_str("</w:tr>");self.edits.push((place..place,s));
        }
        if spans.is_some()&&let Some(g)=child(node,"tblGrid"){self.edits.push((g.range(),format!("<w:tblGrid>{}</w:tblGrid>",grid.iter().map(|v|format!(r#"<w:gridCol w:w="{v}"/>"#)).collect::<String>())));}
    }
    fn new_cell(&mut self,model:Option<(Node<'x,'x>,&super::Cell)>,cell:&'x super::Cell,near:Option<(Node<'x,'x>,&'x Paragraph)>,span:Option<usize>)->String{
        let mut p=Props::new(self.xml,model.and_then(|m|child(m.0,"tcPr")),TCPR);cell_props(&mut p,model.map(|m|m.1),cell,span);if !p.items.iter().any(|i|i.0=="tcW"){p.put("tcW",format!(r#"<w:tcW w:w="{}" w:type="dxa"/>"#,cell.width));}
        let ps:Vec<_>=cell.paragraphs.iter().collect();format!("<w:tc>{}{}</w:tc>",p.finish("tcPr"),self.paragraphs(&[],&ps,near))
    }
    fn row(&mut self,node:Node<'x,'x>,old:&'x Row,new:&'x Row,spans:Option<&[usize]>){
        if old.head!=new.head{let raw=child(node,"trPr");let mut t=Props::new(self.xml,raw,&[]);t.remove("tblHeader");if new.head{let at=t.items.iter().position(|i|matches!(i.0.as_str(),"ins"|"del"|"trPrChange")).unwrap_or(t.items.len());t.items.insert(at,("tblHeader".into(),"<w:tblHeader/>".into(),vec![]));}let s=t.finish("trPr");let r=raw.map(|n|n.range()).unwrap_or_else(||{let at=node.children().find(|n|w(*n)==Some("tc")).unwrap().range().start;at..at});self.edits.push((r,s));}
        let cells:Vec<_>=node.children().filter(|n|w(*n)==Some("tc")).collect();
        if self.track.is_some()&&old.cells.len()!=new.cells.len(){self.warn("Column changes are saved without tracking.");}
        let pairs:Vec<(usize,usize)>=if old.cells.len()==new.cells.len(){(0..cells.len()).map(|i|(i,i)).collect()}else{diff(old.cells.len(),new.cells.len(),&|i,j|old.cells[i].paragraphs==new.cells[j].paragraphs)};
        for (i,n) in cells.iter().enumerate(){if !pairs.iter().any(|p|p.0==i){self.edits.push((n.range(),String::new()));}}
        for (i,j) in &pairs{
            let (a,b)=(&old.cells[*i],&new.cells[*j]);
            let raw=child(cells[*i],"tcPr");let had=raw.and_then(|n|child(n,"gridSpan")).and_then(|n|n.attribute((W,"val"))).and_then(|v|v.parse::<usize>().ok()).unwrap_or(1);let span=spans.map(|s|s[*j]).filter(|s|*s!=had);
            if a.width!=b.width||a.look!=b.look||span.is_some(){let mut p=Props::new(self.xml,raw,TCPR);cell_props(&mut p,Some(a),b,span);let s=p.finish("tcPr");let r=raw.map(|n|n.range()).unwrap_or_else(||{let at=cells[*i].children().next().unwrap().range().start;at..at});self.edits.push((r,s));}
            if a.paragraphs!=b.paragraphs{
                let nodes=cell_paragraphs(cells[*i]);let mut anchors=diff(a.paragraphs.len(),b.paragraphs.len(),&|x,y|a.paragraphs[x]==b.paragraphs[y]);anchors.push((a.paragraphs.len(),b.paragraphs.len()));
                let (mut x,mut y)=(0,0);
                for (nx,ny) in anchors{
                    if nx>x||ny>y{
                        let olds:Vec<_>=(x..nx).map(|k|(nodes[k],&a.paragraphs[k])).collect();let news:Vec<_>=b.paragraphs[y..ny].iter().collect();let k=x.saturating_sub(1).min(nodes.len()-1);
                        let s=if news.is_empty(){if self.track.is_some(){olds.iter().map(|o|self.delete_markup(o.0)).collect()}else{String::new()}}else{self.paragraphs(&olds,&news,Some((nodes[k],&a.paragraphs[k])))};
                        if olds.is_empty(){let at=if x==0{nodes[0].range().start}else{nodes[x-1].range().end};self.edits.push((at..at,s));}
                        else{for (n,_) in &olds[1..]{self.edits.push((n.range(),String::new()));}self.edits.push((olds[0].0.range(),s));}
                    }
                    x=nx+1;y=ny+1;
                }
            }
        }
        for j in 0..new.cells.len(){
            if pairs.iter().any(|p|p.1==j){continue;}
            let before=pairs.iter().rfind(|p|p.1<j).map(|p|p.0);let model=before.unwrap_or(0);let place=if before.is_some(){cells[model].range().end}else{cells[0].range().start};
            let near=cell_paragraphs(cells[model]).first().copied().and_then(|n|old.cells[model].paragraphs.first().map(|p|(n,p)));let s=self.new_cell(Some((cells[model],&old.cells[model])),&new.cells[j],near,spans.map(|s|s[j]));self.edits.push((place..place,s));
        }
    }
    fn new_table(&mut self,t:&'x Table)->String{
        let mut s=String::from(r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/><w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid>"#);
        let (grid,spans)=super::table_grid(t);for w in grid{s.push_str(&format!(r#"<w:gridCol w:w="{w}"/>"#));}s.push_str("</w:tblGrid>");
        for (r,spans) in t.rows.iter().zip(spans){s.push_str("<w:tr>");let ins=self.track.as_ref().map(|a|format!("<w:ins {a}/>")).unwrap_or_default();if r.head||!ins.is_empty(){s.push_str(&format!("<w:trPr>{}{ins}</w:trPr>",if r.head{"<w:tblHeader/>"}else{""}));}for (c,n) in r.cells.iter().zip(spans){s.push_str(&self.new_cell(None,c,None,Some(n)));}s.push_str("</w:tr>");}s.push_str("</w:tbl>");s
    }

    // ---- paragraphs
    fn paragraphs(&mut self,olds:&[(Node<'x,'x>,&'x Paragraph)],news:&[&'x Paragraph],near:Option<(Node<'x,'x>,&'x Paragraph)>)->String{
        if olds.len()==news.len()&&olds.len()>1&&olds.iter().zip(news).all(|((_,a),b)|related(&shown(a),&shown(b))){
            return olds.iter().zip(news).map(|(a,b)|self.group(&[*a],&[*b],near)).collect();
        }
        self.group(olds,news,near)
    }
    /// Rewrite a run of paragraphs by aligning their characters, including
    /// paragraph marks, so splits, joins and edits all keep source formatting.
    fn group(&mut self,olds:&[(Node<'x,'x>,&'x Paragraph)],news:&[&'x Paragraph],near:Option<(Node<'x,'x>,&'x Paragraph)>)->String{
        let ctx=self.ctx;let xml=self.xml;
        let mut sources:Vec<Source>=olds.iter().map(|(n,p)|atoms(*n,p,ctx)).collect();let count=sources.len();
        if let Some((n,p))=near{sources.push(atoms(n,p,ctx));}
        let mut units:Vec<Unit>=vec![];let mut zeros:Vec<(usize,usize,usize)>=vec![];
        let project=|k:usize,s:&'_ Source<'x,'x>,units:&mut Vec<Unit<'x>>,zeros:&mut Vec<(usize,usize,usize)>|{
            let mut styles=s.base.runs.iter().flat_map(|r|r.text.chars().map(move |c|(c,&r.style)));
            if s.mapped{for (i,a) in s.atoms.iter().enumerate(){if a.kind==AtomKind::Zero{zeros.push((units.len(),k,i));}for ch in a.text.chars(){let st=styles.next().map(|v|v.1);units.push(Unit{ch,para:k,atom:i,style:st});}}}
            else{for (ch,st) in styles{units.push(Unit{ch,para:k,atom:NONE,style:Some(st)});}}
            units.push(Unit{ch:'\r',para:k,atom:NONE,style:None});
        };
        for (k,s) in sources[..count].iter().enumerate(){
            project(k,s,&mut units,&mut zeros);
            if !s.mapped&&s.atoms.iter().any(|a|a.kind==AtomKind::Zero||a.text.starts_with('⟦')){self.warnings.push("Some hidden markup in an edited paragraph could not be kept.".into());}
        }
        let total=units.len();if count<sources.len(){project(count,&sources[count],&mut units,&mut vec![]);}
        struct New<'s>{ch:char,style:Option<&'s Style>,para:usize,link:bool}
        let mut fresh:Vec<New>=vec![];
        for (k,p) in news.iter().enumerate(){
            for r in &p.runs{let link=r.style.link.as_ref().is_some_and(|u|*u==r.text&&valid_url(u));fresh.extend(r.text.chars().map(|ch|New{ch,style:Some(&r.style),para:k,link}));}
            fresh.push(New{ch:'\r',style:None,para:k,link:false});
        }
        let is_mark=|u:&Unit|u.style.is_none()&&u.ch=='\r';
        let mut keep:Vec<Option<usize>>=vec![None;fresh.len()];
        for (i,j) in diff(total,fresh.len(),&|i,j|units[i].ch==fresh[j].ch&&is_mark(&units[i])==fresh[j].style.is_none()){keep[j]=Some(i);}
        // Tiny accidental matches inside rewritten text would scatter formatting.
        let mut j=0;while j<fresh.len(){
            let Some(i)=keep[j] else{j+=1;continue;};let mut e=j+1;while e<fresh.len()&&keep[e]==Some(i+e-j){e+=1;}
            let edge=j==0||e==fresh.len()||i==0||i+e-j==total;
            if !edge&&e-j<3&&(j..e).all(|k|units[i+k-j].atom!=NONE&&sources[units[i+k-j].para].atoms[units[i+k-j].atom].kind==AtomKind::Text&&fresh[k].ch.is_alphanumeric())&&keep[j-1].is_none()&&keep[e].is_none(){for k in j..e{keep[k]=None;}}
            j=e;
        }
        let mut back:Vec<Option<usize>>=vec![None;total];for (j,i) in keep.iter().enumerate(){if let Some(i)=i{back[*i]=Some(j);}}
        if self.track.is_some(){
            if sources[..count].iter().any(|s|!s.mapped){self.untrackable=true;return String::new();}
            // Each result paragraph continues one source paragraph; text joined from others is recorded as moved text.
            for k in 0..news.len(){
                let mine:Vec<usize>=(0..fresh.len()).filter(|j|fresh[*j].para==k&&fresh[*j].style.is_some()&&keep[*j].is_some()).collect();
                let mut votes:BTreeMap<usize,usize>=BTreeMap::new();for j in &mine{*votes.entry(units[keep[*j].unwrap()].para).or_default()+=1;}
                let best=votes.iter().max_by_key(|v|(*v.1,usize::MAX-*v.0)).map(|v|*v.0);
                for j in mine{if Some(units[keep[j].unwrap()].para)!=best{keep[j]=None;}}
            }
            let marks:Vec<usize>=(0..fresh.len()).filter(|j|fresh[*j].style.is_none()).collect();let mut was=HashMap::new();
            for j in &marks{if let Some(i)=keep[*j].take(){was.insert(units[i].para,*j);}}
            for (i,u) in units[..total].iter().enumerate().filter(|(_,u)|is_mark(u)){
                let last=(0..fresh.len()).rev().find(|j|fresh[*j].style.is_some()&&keep[*j].is_some_and(|i|units[i].para==u.para));
                let to=match last{Some(j)=>Some(marks[fresh[j].para]),None=>was.get(&u.para).copied().filter(|m|!(0..fresh.len()).any(|j|fresh[j].para==fresh[*m].para&&keep[j].is_some()))};
                if let Some(j)=to{keep[j]=Some(i);}
            }
            // A paragraph rewritten from scratch replaces the content of the one it stands for.
            let mut from=0;
            for k in 0..news.len(){
                let source=|k:usize|(0..fresh.len()).filter(|j|fresh[*j].para==k).find_map(|j|keep[j]).map(|i|units[i].para);
                if let Some(p)=source(k){from=from.max(p+1);continue;}
                let limit=(k+1..news.len()).find_map(source).unwrap_or(count);
                if from<limit&&let Some(i)=(0..total).find(|i|units[*i].para==from&&is_mark(&units[*i])){keep[marks[k]]=Some(i);from+=1;}
            }
            back=vec![None;total];for (j,i) in keep.iter().enumerate(){if let Some(i)=i&&*i<total{back[*i]=Some(j);}}
        }
        // A typed note marker must not borrow characters from surrounding text.
        for (k,p) in news.iter().enumerate(){
            let first=fresh.iter().position(|n|n.para==k).unwrap_or(0);let text:Vec<char>=shown(p).chars().collect();let mut at=0;
            while at+4<text.len(){
                if text[at]=='['&&text[at+1]=='['&&NOTE_TAGS.iter().any(|t|text[at+2..].iter().take(t.0.len()+2).copied().eq(t.0.chars().chain(": ".chars())))
                    &&let Some(len)=text[at..].windows(2).position(|v|v==[']',']']){
                    let range=first+at..first+at+len+2;if range.clone().any(|j|keep[j].is_none()){for j in range{if let Some(i)=keep[j].take(){back[i]=None;}}}at+=len+2;
                }else{at+=1;}
            }
        }
        // Atomic units survive whole or not at all.
        let mut atom_units:HashMap<(usize,usize),Vec<usize>>=HashMap::new();for (i,u) in units[..total].iter().enumerate(){if u.atom!=NONE{atom_units.entry((u.para,u.atom)).or_default().push(i);}}
        let whole=|v:&[usize],back:&[Option<usize>]|v.iter().all(|i|back[*i].is_some())&&v.windows(2).all(|p|back[p[1]]==back[p[0]].map(|j|j+1));
        let mut broken:HashSet<(usize,usize)>=HashSet::new();
        let release=|v:&[usize],back:&mut Vec<Option<usize>>,keep:&mut Vec<Option<usize>>|for i in v{if let Some(j)=back[*i].take(){keep[j]=None;}};
        for ((p,a),v) in &atom_units{
            let atom=&sources[*p].atoms[*a];if atom.kind!=AtomKind::Unit{continue;}
            let image=atom.text=="\u{fffc}"&&back[v[0]].is_some_and(|j|units[v[0]].style.and_then(|s|s.image.as_ref())!=fresh[j].style.and_then(|s|s.image.as_ref()));
            if !whole(v,&back)||image{release(v,&mut back,&mut keep);}
        }
        for (p,s) in sources[..count].iter().enumerate(){if !s.mapped{continue;}for g in &s.links{
            let label:Vec<usize>=g.atoms.iter().flat_map(|a|atom_units.get(&(p,*a)).cloned().unwrap_or_default()).collect();
            let intact=match g.shown{Some(v)=>{let target=&atom_units[&(p,v)];let home=back[target[0]].map(|j|fresh[j].para);
                // A split inside the label leaves part of it without the shown address.
                whole(target,&back)&&label.iter().any(|i|back[*i].is_some())&&label.iter().filter_map(|i|back[*i]).all(|j|Some(fresh[j].para)==home)},None=>whole(&label,&back)};
            if !intact&&self.track.is_some(){release(&label,&mut back,&mut keep);if let Some(v)=g.shown{release(&atom_units[&(p,v)],&mut back,&mut keep);}broken.extend(g.containers.iter().map(|c|(p,*c)));}
            else if !intact{broken.extend(g.containers.iter().map(|c|(p,*c)));match g.shown{Some(v)=>release(&atom_units[&(p,v)],&mut back,&mut keep),None=>release(&label,&mut back,&mut keep)}}
        }}
        // A field whose whole result was deleted goes with it.
        let mut gone:HashSet<usize>=HashSet::new();let mut deleted_fields:HashSet<usize>=HashSet::new();let mut stack=vec![];
        for (z,(pos,p,a)) in zeros.iter().enumerate(){match sources[*p].atoms[*a].field{1=>stack.push((z,*pos)),3=>if let Some((start,from))=stack.pop(){let same=|i:usize|units[i].style.and_then(|s|s.field.as_ref()).is_some_and(|f|fresh.iter().any(|n|n.style.and_then(|s|s.field.as_ref()).is_some_and(|g|g.id==f.id)));if from<*pos&&(from..*pos).all(|i|back[i].is_none())&&!(from..*pos).any(same){gone.extend(start..=z);if self.track.is_some(){deleted_fields.extend(start..=z);}}},_=>{}}}
        for (z,(_,p,a)) in zeros.iter().enumerate(){let n=&xml[sources[*p].atoms[*a].range.clone()];if n.starts_with("<w:proofErr")||n.starts_with("<w:lastRenderedPageBreak"){gone.insert(z);deleted_fields.remove(&z);}}
        // Unchanged neighbours determine what inserted text inherits.
        #[derive(Clone)]struct Hunk{base:Option<usize>,path:(usize,Vec<usize>),deleted:Option<usize>,after:Option<usize>}
        let usable=|i:usize|units.get(i).is_some_and(|u|u.atom!=NONE&&sources[u.para].atoms[u.atom].run.is_some());
        let path_of=|i:Option<usize>|i.filter(|i|units[*i].atom!=NONE).map(|i|(units[i].para,sources[units[i].para].atoms[units[i].atom].path.clone()));
        let mut hunks:Vec<Option<Hunk>>=vec![None;fresh.len()];let mut j=0;let mut last:Option<usize>=None;
        while j<fresh.len(){
            if let Some(i)=keep[j]{last=Some(i);j+=1;continue;}
            let mut e=j;while e<fresh.len()&&keep[e].is_none(){e+=1;}
            let from=last.map_or(0,|i|i+1);let to=if e<fresh.len(){keep[e].unwrap()}else{total};
            let removed:Vec<usize>=(from..to).filter(|i|units[*i].atom!=NONE).collect();
            let left=last.filter(|i|units[*i].atom!=NONE);let right=(to<total&&units[to].atom!=NONE).then_some(to);
            let shared=removed.first().and_then(|f|path_of(Some(*f))).filter(|p|removed.iter().all(|i|path_of(Some(*i)).as_ref()==Some(p)));
            let path=shared.unwrap_or_else(||match (path_of(left),path_of(right)){(Some(a),Some(b)) if a.0==b.0=>(a.0,a.1.iter().zip(&b.1).take_while(|(x,y)|x==y).map(|v|*v.0).collect()),_=>(0,vec![])});
            let choices=[removed.first().copied(),left.filter(|i|path_of(Some(*i)).is_some_and(|p|p.1==path.1)),right.filter(|i|path_of(Some(*i)).is_some_and(|p|p.1==path.1)),left,right];
            let base=choices.into_iter().flatten().find(|i|usable(*i)).or_else(||(0..from).rev().chain(to..total).find(|i|usable(*i))).or_else(||(total..units.len()).rev().find(|i|usable(*i)&&path_of(Some(*i)).is_some_and(|p|p.1.is_empty())));
            for h in &mut hunks[j..e]{*h=Some(Hunk{base,path:path.clone(),deleted:removed.first().copied(),after:last});}
            j=e;
        }
        // The paragraph each result inherits its paragraph properties from.
        let mut owners:Vec<Option<usize>>=vec![None;news.len()];
        for pass in 0..2{for (j,n) in fresh.iter().enumerate(){if owners[n.para].is_none()&&(pass==1||n.style.is_some()){owners[n.para]=keep[j].map(|i|units[i].para);}}}
        for (j,n) in fresh.iter().enumerate(){if owners[n.para].is_none(){let h=hunks[j].as_ref();owners[n.para]=h.and_then(|h|h.deleted.or(h.after)).map(|i|units[i].para).or(if count>0{Some(0)}else if count<sources.len(){Some(count)}else{None});}}
        let style_id=|p:usize|child(sources[p].node,"pPr").and_then(|n|child(n,"pStyle")).and_then(|n|n.attribute((W,"val")));
        // ---- emit
        let attrs=self.track.clone().unwrap_or_default();let tracked=self.track.is_some();let none=HashSet::new();
        // Controls that were filled in say so, and no longer take their text from elsewhere.
        let mut filled:HashMap<(usize,usize),String>=HashMap::new();
        for (p,s) in sources[..count].iter().enumerate(){for (c,k) in s.containers.iter().enumerate(){if w(k.node)!=Some("sdt"){continue;}
            let mine=|u:&&Unit|u.para==p&&u.atom!=NONE&&s.atoms[u.atom].path.contains(&c);let Some(f)=units[..total].iter().filter(mine).find_map(|u|u.style.and_then(|s|s.field.as_ref())) else{continue};
            let was:String=units[..total].iter().filter(mine).map(|u|u.ch).collect();let now:String=fresh.iter().filter(|n|n.style.and_then(|s|s.field.as_ref()).is_some_and(|g|g.id==f.id)).map(|n|n.ch).collect();if now.is_empty()||was==now{continue;}
            let mut open=xml[k.open.clone()].to_owned();let mut cut=|from:&str,to:&str|if let Some(a)=open.find(from)&&let Some(b)=open[a+from.len()..].find(to){open.replace_range(a..a+from.len()+b+to.len(),"");};cut("<w:showingPlcHdr","/>");cut("<w:dataBinding","/>");cut(" w:fullDate=\"","\"");
            if f.kind==super::FieldKind::Check&&let Some(a)=open.find("<w14:checked ")&&let Some(b)=open[a..].find("w14:val=\"")&&let Some(e)=open[a+b+9..].find('"'){open.replace_range(a+b+9..a+b+9+e,if now.contains(['\u{2612}','\u{2611}']){"1"}else{"0"});}
            filled.insert((p,c),open);}}
        let new_pen=||Pen{attrs:attrs.clone(),filled:filled.clone(),..Pen::default()};
        let inserted_path=|path:&[usize],p:usize|if tracked{path.iter().copied().take_while(|c|!matches!(w(sources[p].containers[*c].node),Some("ins"|"moveTo"))).collect::<Vec<_>>()}else{path.to_vec()};
        let mut out=String::new();let mut pen=new_pen();let mut zero=0;let mut passed=0;let mut sect:Option<Node>=None;let mut used:HashSet<usize>=HashSet::new();
        macro_rules! zero_next{()=>{
            pen.wrap=0;
            if deleted_fields.contains(&zero){let (_,p,a)=zeros[zero];let s=&sources[p];let at=&s.atoms[a];pen.path(xml,&sources,p,&at.path,&none);
                if let Some(r)=at.run{pen.wrap=2;pen.run(&child(s.runs[r],"rPr").map(|n|xml[n.range()].to_owned()).unwrap_or_default());pen.raw(&deleted_text(&xml[at.range.clone()]));pen.close_run();pen.wrap=0;}}
            else if !gone.contains(&zero){let (_,p,a)=zeros[zero];let s=&sources[p];let at=&s.atoms[a];pen.path(xml,&sources,p,&at.path,&broken);
                match at.run{Some(r)=>{pen.run(&child(s.runs[r],"rPr").map(|n|xml[n.range()].to_owned()).unwrap_or_default());pen.raw(&xml[at.range.clone()]);},None=>{pen.close_run();pen.body.push_str(&xml[at.range.clone()]);}}}
            zero+=1;}}
        macro_rules! zeros_to{($pos:expr)=>{while zero<zeros.len()&&zeros[zero].0<=$pos{zero_next!();}}}
        macro_rules! pass_to{($pos:expr)=>{while passed<$pos{let i=passed;zeros_to!(i);
            if tracked&&back[i].is_none()&&units[i].atom!=NONE{let u=&units[i];let s=&sources[u.para];let a=&s.atoms[u.atom];
                let first=i==0||units[i-1].atom!=u.atom||units[i-1].para!=u.para;
                if a.kind!=AtomKind::Virtual&&(a.kind==AtomKind::Text||first){pen.path(xml,&sources,u.para,&a.path,&none);
                    match a.run{Some(r)=>{pen.wrap=2;pen.run(&child(s.runs[r],"rPr").map(|n|xml[n.range()].to_owned()).unwrap_or_default());if a.kind==AtomKind::Text{pen.text(&u.ch.to_string());}else{pen.raw(&deleted_text(&xml[a.range.clone()]));}},
                        None=>{pen.close_run();pen.body.push_str(&format!("<w:del {attrs}>{}</w:del>",&xml[a.range.clone()]));}}pen.wrap=0;}}
            if is_mark(&units[i]){if let Some(s)=child(sources[units[i].para].node,"pPr").and_then(|n|child(n,"sectPr")){sect=Some(s);}}passed+=1;}}}
        // Paragraphs deleted as a whole keep their markup and are only marked.
        let alive:Vec<bool>=(0..count).map(|p|units[..total].iter().enumerate().any(|(i,u)|u.para==p&&back[i].is_some())).collect();
        macro_rules! dead_until{($p:expr)=>{while passed<total&&units[passed].para<$p&&!alive[units[passed].para]{let p=units[passed].para;while passed<total&&units[passed].para==p{passed+=1;}while zero<zeros.len()&&zeros[zero].0<passed{zero+=1;}out.push_str(&self.delete_markup(sources[p].node));}}}
        let mut j=0;let mut source=None;
        while j<fresh.len(){
            let para=fresh[j].para;if tracked&&(j==0||fresh[j-1].para!=para){if let Some(p)=(j..fresh.len()).take_while(|k|fresh[*k].para==para).find_map(|k|keep[k]).filter(|i|*i<total).map(|i|units[i].para){dead_until!(p);source=Some(p);}else{source=None;}}
            let owner=owners[para];let restyled=owner.is_none_or(|o|sources[o].base.heading!=news[para].heading);
            let forced=|p:usize|restyled||owner.is_some_and(|o|o!=p&&style_id(o)!=style_id(p));
            let Some(style)=fresh[j].style else{
                if let Some(i)=keep[j]{pass_to!(i+1);}
                if j+1==fresh.len()&&!tracked{pass_to!(total);zeros_to!(total);}
                pen.finish(xml,&sources);
                let (tag,props)=match owner{
                    Some(o)=>{let first=o<count&&used.insert(o);let s=&sources[o];(if first{open_tag(&xml[s.node.range()])}else{"<w:p>".into()},self.para_props(child(s.node,"pPr"),Some(s.base),news[para],sect.take(),first,keep[j].is_none()))},
                    None=>("<w:p>".into(),self.para_props(None,None,news[para],sect.take(),false,keep[j].is_none()))
                };
                out.push_str(&tag);out.push_str(&props);out.push_str(&pen.body);out.push_str("</w:p>");pen=new_pen();j+=1;if j==fresh.len()&&tracked{dead_until!(count);if passed<total{self.untrackable=true;}}continue;
            };
            pen.wrap=0;
            if let Some(i)=keep[j]{
                pass_to!(i);zeros_to!(i);let u=&units[i];
                if u.atom==NONE{pen.path(xml,&sources,0,&[],&broken);pen.run(&run_props(xml,None,None,style));pen.text(&fresh[j].ch.to_string());j+=1;continue;}
                let s=&sources[u.para];let a=&s.atoms[u.atom];
                match a.kind{
                    AtomKind::Virtual=>j+=a.text.chars().count(),
                    kind=>{
                        pen.path(xml,&sources,u.para,&a.path,&broken);
                        let Some(r)=a.run else{pen.close_run();pen.body.push_str(&xml[a.range.clone()]);j+=a.text.chars().count();continue;};
                        let raw=child(s.runs[r],"rPr");let old=u.style.unwrap();
                        let props=if !forced(u.para)&&same_look(old,style){raw.map(|n|xml[n.range()].to_owned()).unwrap_or_default()}else{let p=run_props(xml,raw,(!forced(u.para)).then_some(old),style);if tracked{changed_run(xml,raw,p,&attrs)}else{p}};
                        pen.run(&props);
                        if kind==AtomKind::Unit{pen.raw(&xml[a.range.clone()]);j+=a.text.chars().count();}else{pen.text(&fresh[j].ch.to_string());j+=1;}
                    }
                }
                continue;
            }
            let h=hunks[j].clone().unwrap();
            match h.deleted{
                _ if tracked&&(source.is_none()||h.deleted.is_some_and(|d|Some(units[d].para)!=source))=>{},
                Some(d)=>{pass_to!(d);zeros_to!(d);},
                // Text typed after a field belongs outside it.
                None=>{let pos=h.after.map_or(0,|i|i+1);if let Some(end)=(zero..zeros.len()).take_while(|z|zeros[*z].0<=pos).filter(|z|sources[zeros[*z].1].atoms[zeros[*z].2].field==3).last(){while zero<=end{zero_next!();}}}
            }
            let mut e=j+1;while e<fresh.len()&&keep[e].is_none()&&fresh[e].style.is_some_and(|s|std::ptr::eq(s,style)){e+=1;}
            let text:String=fresh[j..e].iter().map(|n|n.ch).collect();
            let linked=fresh[j].link&&style.link.as_deref()==Some(text.as_str());
            // Text of a field stays inside it, or brings a new field along.
            let own=style.field.as_ref();let mine=|i:usize|units[i].atom!=NONE&&units[i].style.and_then(|s|s.field.as_ref()).is_some_and(|f|own.is_some_and(|g|g.id==f.id));let home=h.deleted.filter(|i|mine(*i)).or(h.after.filter(|i|*i<total&&mine(*i)));let wrap=own.filter(|_|home.is_none()).map(|f|f.markup(&text));
            if wrap.is_some()||linked{pen.path(xml,&sources,0,&[],&broken);}else if let Some(i)=home{let u=&units[i];pen.path(xml,&sources,u.para,&inserted_path(&sources[u.para].atoms[u.atom].path,u.para),&broken);}else{let path=if h.path.1.is_empty(){vec![]}else{inserted_path(&h.path.1,h.path.0)};pen.path(xml,&sources,h.path.0,&path,&broken);}
            if tracked{pen.wrap=1;}
            if let Some(img)=&style.image{pen.close_run();let s=self.picture(img);if tracked{pen.body.push_str(&format!("<w:ins {attrs}>{s}</w:ins>"));}else{pen.body.push_str(&s);}j=e;continue;}
            let props=match h.base{Some(b)=>{let u=&units[b];let s=&sources[u.para];let raw=child(s.runs[s.atoms[u.atom].run.unwrap()],"rPr");let force=forced(u.para);if !force&&u.style.is_some_and(|o|same_look(o,style)){raw.map(|n|xml[n.range()].to_owned()).unwrap_or_default()}else{run_props(xml,raw,if force{None}else{u.style},style)}},None=>run_props(xml,None,None,style)};
            if linked{let id=self.pkg.relate("hyperlink",&text,true);pen.close_run();pen.body.push_str(&format!(r#"<w:hyperlink xmlns:r="{REL}" r:id="{id}">"#));pen.run(&props);pen.text(&text);pen.close_run();pen.body.push_str("</w:hyperlink>");}
            else if let Some((open,close))=wrap{pen.close_run();pen.body.push_str(&open);pen.run(&props);pen.text(&text);pen.close_run();pen.body.push_str(close);}
            else{pen.run(&props);self.typed(&mut pen,&text);}
            j=e;
        }
        out
    }
    /// Typed text; complete note markers become real notes.
    fn typed(&mut self,pen:&mut Pen,text:&str){
        let mut rest=text;
        while let Some((at,k))=NOTE_TAGS.iter().enumerate().filter_map(|(k,(label,_,_))|rest.find(&format!("[[{label}: ")).map(|p|(p,k))).min(){
            let start=at+NOTE_TAGS[k].0.len()+4;let Some(end)=rest[start..].find("]]") else{break};let value=&rest[start..start+end];
            if value.is_empty()||value.contains("[[")||value.chars().any(char::is_control){break;}
            pen.text(&rest[..at]);let id=self.note(k,value);pen.raw(&format!(r#"<w:{}Reference w:id="{id}"/>"#,NOTE_TAGS[k].1));rest=&rest[start+end+2..];
        }
        pen.text(rest);
    }
    fn note(&mut self,k:usize,value:&str)->i64{
        let (_,tag,plural)=NOTE_TAGS[k];let name=format!("word/{plural}.xml");
        let entry=|id:i64|if k==2{format!(r#"<w:comment w:id="{id}" w:author="Rust Office" w:initials="RO"><w:p><w:r>{}</w:r></w:p></w:comment>"#,wt(value))}else{format!(r#"<w:{tag} w:id="{id}"><w:p><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:{tag}Ref/></w:r><w:r>{}</w:r></w:p></w:{tag}>"#,wt(&format!(" {value}")))};
        if let Some(mut x)=self.original(&name){
            let id=roxmltree::Document::parse(&x).ok().and_then(|d|d.root_element().children().filter_map(|n|n.attribute((W,"id"))?.parse::<i64>().ok()).max()).unwrap_or(0).max(0)+1;
            Package::append(&mut x,&entry(id));self.pkg.changed.insert(name,x.into_bytes());return id;
        }
        // Reuse the ordinary exporter so a new part has the required separators.
        let probe=format!(r#"<w:document xmlns:w="{W}"><w:body><w:p><w:r>{}</w:r></w:p></w:body></w:document>"#,wt(&format!("[[{}: {value}]]",NOTE_TAGS[k].0)));
        if let Ok(n)=notes::export(&probe)&&let Some((_,x))=n.parts.into_iter().next(){
            self.pkg.names.insert(name.clone());self.pkg.changed.insert(name,x.into_bytes());self.pkg.declare(&format!(r#"<Override PartName="/word/{plural}.xml" ContentType="{WPNS}.{plural}+xml"/>"#));self.pkg.relate(plural,&format!("{plural}.xml"),false);
        }
        1
    }
    fn picture(&mut self,img:&Image)->String{
        let n=self.next_id;self.next_id+=1;
        if let Some(e)=img.object.as_deref().and_then(|o|o.equation()){return crate::equation::write(e);}
        if let Some(g)=nest::grid(img){return self.nested(g).unwrap_or_else(|e|{self.warn(&format!("A table inside a cell could not be saved: {e}"));String::new()});}
        if let Some(c)=img.object.as_deref().and_then(|o|o.chart()){let Some(id)=self.chart(c) else{return String::new()};return crate::object_xml::write(img,n,"",&id,&[],Some(self.xml)).unwrap_or_default();}
        let ids:Vec<String>=crate::object_xml::inside(img).into_iter().map(|p|match p.object.as_deref().and_then(|o|o.chart()){Some(c)=>self.chart(c).unwrap_or_default(),None=>self.pkg.add("media/image","png","image",p.png,None)}).collect();
        let id=self.pkg.add("media/image","png","image",crate::object_xml::media(img).unwrap_or_else(|_|img.png.clone()),None);if let Some(x)=crate::object_xml::write(img,n,&id,"",&ids,Some(self.xml)){return x;}
        pictures::drawing_xml(img,n).replace(&format!("\"rIdImage{n}\""),&format!("\"{id}\"")).replacen("<w:drawing>",&format!(r#"<w:drawing xmlns:r="{REL}" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#),1)
    }
    /// A chart with its data; gives the relationship to it.
    fn chart(&mut self,c:&crate::charts::Chart)->Option<String>{
        let free=|a:&str,b:&str|(1..).find(|k|!self.pkg.names.contains(&format!("word/{a}{k}{b}"))).unwrap_or(1);let (part,k)=(free("charts/chart",".xml"),free("embeddings/Chart_data",".xlsx"));
        let Ok(book)=crate::object_xml::workbook(c) else{return None};let id=self.pkg.add("charts/chart","xml","chart",crate::object_xml::chart_xml(c).into_bytes(),Some(crate::object_xml::CHART_TYPE));
        for (name,data) in [(format!("word/charts/_rels/chart{part}.xml.rels"),crate::object_xml::chart_rels(&format!("Chart_data{k}.xlsx")).into_bytes()),(format!("word/embeddings/Chart_data{k}.xlsx"),book)]{self.pkg.names.insert(name.clone());self.pkg.changed.insert(name,data);}
        self.pkg.declare(&format!(r#"<Override PartName="/word/embeddings/Chart_data{k}.xlsx" ContentType="{}"/>"#,crate::object_xml::BOOK_TYPE));
        Some(id)
    }
    /// Number of the list that a paragraph belongs to, made when the file has none like it.
    fn list(&mut self,p:&Paragraph)->usize{
        let at=self.plan.of.get(&(p as *const _ as usize)).copied();let def=at.map_or_else(||p.num.clone().unwrap_or_else(||lists::defaults(p.list).clone()),|k|self.plan.defs[k].0.clone());
        if def.id>0&&self.known.get(&def.id.to_string()).is_some_and(|d|*d==def){return def.id as usize;}
        let key=at.unwrap_or(usize::MAX-(p.list==ListKind::Bullet) as usize);if let Some(n)=self.lists.get(&key){return *n;}
        let make=|a:usize,n:usize|(lists::shape_xml(&def,a),lists::num_xml(&def,n,a,false));
        let name="word/numbering.xml";let mut num=1;let mut done=false;
        if let Some(x)=self.original(name)&&let Ok(d)=roxmltree::Document::parse(&x){
            let kids:Vec<_>=d.root_element().children().filter(|n|n.is_element()).collect();let max=|tag:&str,id:&str|kids.iter().filter(|n|w(**n)==Some(tag)).filter_map(|n|n.attribute((W,id))?.parse::<usize>().ok()).max();
            num=max("num","numId").unwrap_or(0)+1;let (a,n)=make(max("abstractNum","abstractNumId").map_or(0,|v|v+1),num);
            // Definitions must precede instances.
            let last=|tag:&str|kids.iter().rfind(|n|w(**n)==Some(tag)).map(|n|n.range().end);
            let first=kids.iter().find(|n|matches!(w(**n),Some("num"|"numIdMacAtCleanup"))).map(|n|n.range().start);
            if let Some(at)=first.or(last("abstractNum")){let end=last("num").unwrap_or(at);self.pkg.changed.insert(name.into(),apply(&x,vec![(at..at,a),(end..end,n)]).into_bytes());done=true;}
            else{let mut x=x.clone();Package::append(&mut x,&format!("{a}{n}"));self.pkg.changed.insert(name.into(),x.into_bytes());done=true;}
        }
        if !done{let (a,n)=make(0,1);self.pkg.changed.insert(name.into(),format!(r#"<w:numbering xmlns:w="{W}">{a}{n}</w:numbering>"#).into_bytes());self.pkg.declare(&format!(r#"<Override PartName="/word/numbering.xml" ContentType="{WPNS}.numbering+xml"/>"#));self.pkg.relate("numbering","numbering.xml",false);}
        self.lists.insert(key,num);num
    }
    /// The look of a paragraph with these properties and nothing else.
    fn given(&mut self,p:&Props)->Option<Paragraph>{
        let raw:String=p.items.iter().filter(|i|!matches!(i.0.as_str(),"rPr"|"sectPr"|"pPrChange"|"?")).map(|i|i.1.as_str()).collect();if let Some(v)=self.looks.get(&raw){return v.clone();}
        let look=||->Option<Paragraph>{let styles=self.original("word/styles.xml");let d=styles.as_deref().map(roxmltree::Document::parse).transpose().ok()?;let mut c=super::styles::Catalog::new(d.as_ref());c.numbers=self.known.clone();let x=format!(r#"<w:pPr xmlns:w="{W}">{raw}</w:pPr>"#);let q=roxmltree::Document::parse(&x).ok()?;Some(super::plain_paragraph(&c,Some(q.root_element())).0)};
        let v=look();self.looks.insert(raw,v.clone());v
    }
    fn para_props(&mut self,raw:Option<Node>,old:Option<&Paragraph>,new:&Paragraph,sect:Option<Node>,first:bool,inserted:bool)->String{
        let mut p=Props::new(self.xml,raw,PPR);p.remove("sectPr");
        // A revision of the original paragraph mark belongs to one paragraph only.
        if raw.is_some()&&!first{p.remove("pPrChange");}
        if let Some(r)=raw.and_then(|n|child(n,"rPr"))&&!first{let mut m=Props::new(self.xml,Some(r),RPR);for v in ["ins","del","moveFrom","moveTo","rPrChange"]{m.remove(v);}let s=m.finish("rPr");if s.is_empty(){p.remove("rPr");}else{p.put("rPr",s);}}
        if inserted&&let Some(a)=&self.track{let mut m=Props::new(self.xml,raw.and_then(|n|child(n,"rPr")),RPR);for v in ["ins","del","moveFrom","moveTo","rPrChange"]{m.remove(v);}m.put("ins",format!("<w:ins {a}/>"));p.put("rPr",m.finish("rPr"));}
        let heading=old.is_none_or(|o|o.heading!=new.heading);
        if heading{p.remove("outlineLvl");p.remove("pStyle");if new.heading>0{if let Some(id)=self.headings.get(&new.heading).cloned(){p.val("pStyle",esc(&id));}p.val("outlineLvl",new.heading-1);}}
        // With another style, only what this one does not give has to be said.
        let given=if heading{self.given(&p)}else{None};let old=if heading{given.as_ref()}else{old};
        let list=old.map_or(new.list!=ListKind::None,|o|(o.list,o.level,&o.num)!=(new.list,new.level,&new.num));
        if old.is_none_or(|o|o.align!=new.align){p.val("jc",match new.align{Align::Left=>"left",Align::Center=>"center",Align::Right=>"right",Align::Justify=>"both"});}
        if old.is_none_or(|o|o.page_break_before!=new.page_break_before){if new.page_break_before||old.is_some(){p.val("pageBreakBefore",new.page_break_before as u8);}else{p.remove("pageBreakBefore");}}
        for (bit,tag) in [(4,"keepNext"),(2,"keepLines")]{if old.is_none_or(|o|o.keep&bit!=new.keep&bit){if new.keep&bit!=0||old.is_some(){p.val(tag,(new.keep&bit!=0) as u8);}else{p.remove(tag);}}}
        if list{let raw=if new.list==ListKind::None{r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="0"/></w:numPr>"#.into()}else{format!(r#"<w:numPr><w:ilvl w:val="{}"/><w:numId w:val="{}"/></w:numPr>"#,new.level,self.list(new))};p.put("numPr",raw);}
        let s=new.spacing;macro_rules! moved{($f:ident)=>{old.is_none_or(|o|o.spacing.$f!=s.$f)}}
        if moved!(before){p.attrs("spacing",&["beforeAutospacing","beforeLines"],&[("before",s.before.to_string())]);}
        if moved!(after){p.attrs("spacing",&["afterAutospacing","afterLines"],&[("after",s.after.to_string())]);}
        if moved!(line){p.attrs("spacing",&[],&[("line",s.line.to_string()),("lineRule","auto".into())]);}
        let bare=Vec::new();let had=old.map_or(&bare,|o|&o.tabs);if *had!=new.tabs{let x=lists::tabs_xml(&new.tabs,had);if x.is_empty(){p.remove("tabs");}else{p.put("tabs",x);}}
        let was=old.map_or(lists::Band::default(),|o|o.band);if was.fill!=new.band.fill{p.put("shd",lists::fill_xml(&new.band,true));}
        if (was.edges,was.color,was.width)!=(new.band.edges,new.band.color,new.band.width){p.put("pBdr",lists::border_xml(&new.band,true));}
        if old.is_some_and(|o|(o.kin!=0)!=(new.kin!=0)){p.val("contextualSpacing",(new.kin!=0) as u8);}
        if new.list!=ListKind::None&&new.num.is_none()&&(s.left,s.right,s.first)==(0,0,0){if list||moved!(left)||moved!(first){p.remove("ind");}}
        else{
            if list||moved!(left){p.attrs("ind",&["start","leftChars","startChars"],&[("left",s.left.to_string())]);}
            if moved!(right){p.attrs("ind",&["end","rightChars","endChars"],&[("right",s.right.to_string())]);}
            if list||moved!(first){p.attrs("ind",&["firstLine","hanging","firstLineChars","hangingChars"],&[(if s.first<0{"hanging"}else{"firstLine"},s.first.abs().to_string())]);}
        }
        if let Some(a)=self.track.clone().filter(|_|first&&!inserted){
            let base=|p:&Props|p.items.iter().filter(|i|!matches!(i.0.as_str(),"rPr"|"sectPr"|"pPrChange")).map(|i|i.1.as_str()).collect::<String>();let was=base(&Props::new(self.xml,raw,PPR));
            if was!=base(&p){p.put("pPrChange",format!("<w:pPrChange {a}><w:pPr>{was}</w:pPr></w:pPrChange>"));}
        }
        // A new part begins with everything of the part that it was cut from.
        if let Some(to)=new.section{let from=sect.or_else(||raw.and_then(|r|r.document().descendants().find(|n|w(*n)==Some("sectPr")&&n.range().start>=r.range().end)));let mut q=Props::new(self.xml,from,SECT);let had=from.map_or(PageSetup{width:0,height:0,left:-1,..PageSetup::default()},super::section_of);
            if from.is_some()&&had==to{if let Some(n)=from{p.put("sectPr",self.xml[n.range()].to_owned());}}else{set_section(&mut q,to,had);p.put("sectPr",q.finish("sectPr"));}}
        p.finish("pPr")
    }

    // ---- page setup, headers and footers of the final section
    fn section(&mut self,body:Node<'x,'x>,old:&Document,new:&Document){
        let (a,b)=(&old.parts,&new.parts);
        let header=(&a.header,&a.watermark,a.header_align)!=(&b.header,&b.watermark,b.header_align);let footer=(&a.footer,a.numbering,a.footer_align)!=(&b.footer,b.numbering,b.footer_align);
        let rich=!b.pool.is_empty();let (header,footer)=(header&&!rich,footer&&!rich);if old.setup==new.setup&&!header&&!footer{return;}
        let node=child(body,"sectPr");let mut p=Props::new(self.xml,node,SECT);
        for (changed,top) in [(footer,false),(header,true)]{
            if !changed{continue;}
            let (kind,present)=if top{("header",b.has_header())}else{("footer",b.has_footer())};let tag=format!("{kind}Reference");
            p.items.retain(|i|i.0!=tag||i.2.iter().any(|(k,v)|k=="type"&&v!="default"));
            if present{let id=self.pkg.add(kind,"xml",kind,page_parts::xml(b,top).into_bytes(),Some(&format!("{WPNS}.{kind}+xml")));p.items.insert(0,(tag.clone(),format!(r#"<w:{tag} xmlns:r="{REL}" w:type="default" r:id="{id}"/>"#),vec![]));}
        }
        set_section(&mut p,new.setup,old.setup);
        let xml=p.finish("sectPr");
        match node{Some(n)=>self.edits.push((n.range(),xml)),None=>{let at=body.range().end-"</w:body>".len();self.edits.push((at..at,xml));}}
        if (header||footer)&&body.descendants().filter(|n|w(*n)==Some("sectPr")).count()>1{self.warn("Header changes were applied to the last section only.");}
    }
}
/// Write what differs between two page setups into the properties of a section.
fn set_section(p:&mut Props,s:PageSetup,o:PageSetup){
    if (s.width,s.height)!=(o.width,o.height){p.attrs("pgSz",&["code"],&[("w",s.width.to_string()),("h",s.height.to_string()),("orient",if s.width>s.height{"landscape"}else{"portrait"}.into())]);}
    let margins=|s:PageSetup|(s.left,s.right,s.top,s.bottom);
    if margins(s)!=margins(o){let mut set=vec![("top",s.top.to_string()),("right",s.right.to_string()),("bottom",s.bottom.to_string()),("left",s.left.to_string())];if !p.items.iter().any(|i|i.0=="pgMar"){set.extend([("header",s.up.to_string()),("footer",s.down.to_string()),("gutter","0".into())]);}p.attrs("pgMar",&[],&set);}
    if s.border!=o.border{if s.border{let side=|n:&str|format!(r#"<w:{n} w:val="single" w:sz="6" w:space="9" w:color="30343A"/>"#);p.put("pgBorders",format!(r#"<w:pgBorders w:offsetFrom="page">{}{}{}{}</w:pgBorders>"#,side("top"),side("left"),side("bottom"),side("right")));}else{p.remove("pgBorders");}}
    if (s.columns,s.gutter)!=(o.columns,o.gutter){if s.columns>1{p.put("cols",format!(r#"<w:cols w:num="{}" w:space="{}"/>"#,s.columns,s.gutter));}else{p.put("cols",r#"<w:cols w:space="720"/>"#.into());}}
    if (s.up,s.down)!=(o.up,o.down)&&(o.width>0||s.up!=360||s.down!=360){if p.items.iter().any(|i|i.0=="pgMar"){p.attrs("pgMar",&[],&[("header",s.up.to_string()),("footer",s.down.to_string())]);}else{p.attrs("pgMar",&[],&[("top",s.top.to_string()),("right",s.right.to_string()),("bottom",s.bottom.to_string()),("left",s.left.to_string()),("header",s.up.to_string()),("footer",s.down.to_string()),("gutter","0".into())]);}}
    if s.first!=o.first{if s.first{p.put("titlePg","<w:titlePg/>".into());}else{p.remove("titlePg");}}
    if (s.number,s.form)!=(o.number,o.form){let mut v=vec![];if s.number>=0{v.push(("start",s.number.to_string()));}if s.form>0{v.push(("fmt",heads::FORMS[s.form as usize%5].into()));}p.remove("pgNumType");if !v.is_empty(){p.attrs("pgNumType",&[],&v);}}
    if s.start!=o.start{p.val("type",super::STARTS[s.start as usize%4]);}
}
/// Run markup as it must appear inside a tracked deletion.
fn deleted_text(s:&str)->String{s.replace("<w:t>","<w:delText>").replace("<w:t ","<w:delText ").replace("</w:t>","</w:delText>").replace("<w:instrText","<w:delInstrText").replace("</w:instrText>","</w:delInstrText>")}
/// New run properties that remember the previous ones as a formatting revision.
fn changed_run(xml:&str,raw:Option<Node>,new:String,attrs:&str)->String{
    let mut old=Props::new(xml,raw,RPR);old.remove("rPrChange");let old=old.finish("rPr");if old==new{return raw.map(|n|xml[n.range()].to_owned()).unwrap_or_default();}
    let change=format!("<w:rPrChange {attrs}>{}</w:rPrChange>",if old.is_empty(){"<w:rPr/>"}else{&old});
    match new.strip_suffix("</w:rPr>"){Some(s)=>format!("{s}{change}</w:rPr>"),None=>format!("<w:rPr>{change}</w:rPr>")}
}
/// Give new revisions unused numbers, and renumber copies made by splitting.
fn number_revisions(before:&str,after:String)->io::Result<String>{
    const KINDS:&[&str]=&["ins","del","moveFrom","moveTo","rPrChange","pPrChange","sectPrChange","tblPrChange","trPrChange","tcPrChange","tblGridChange","tblPrExChange","numberingChange","cellIns","cellDel","cellMerge"];
    // Numbers are placed before parsing because the marker is not an XML character.
    let highest=|s:&str|s.split("w:id=\"").skip(1).filter_map(|v|v.split('"').next()?.parse::<i64>().ok()).max().unwrap_or(0);
    let mut next=highest(before).max(highest(&after)).clamp(0,i32::MAX as i64-2_000_000)+1;
    let mut s=String::with_capacity(after.len());for (i,piece) in after.split(REVISION).enumerate(){if i>0{s.push_str(&next.to_string());next+=1;}s.push_str(piece);}
    let ids=|x:&str|->io::Result<Vec<(String,Range<usize>)>>{let d=roxmltree::Document::parse(x).map_err(invalid)?;Ok(d.descendants().filter(|n|w(*n).is_some_and(|v|KINDS.contains(&v))).filter_map(|n|n.attribute_node((W,"id")).map(|a|(a.value().to_owned(),a.range_value()))).collect())};
    let mut known:HashMap<String,usize>=HashMap::new();for (v,_) in ids(before)?{*known.entry(v).or_default()+=1;}
    let mut edits=vec![];let mut seen:HashMap<String,usize>=HashMap::new();
    for (v,r) in ids(&s)?{let n=seen.entry(v.clone()).or_default();*n+=1;if *n>known.get(&v).copied().unwrap_or(1).max(1){edits.push((r,next.to_string()));next+=1;}}
    Ok(if edits.is_empty(){s}else{apply(&s,edits)})
}
/// Accept or reject every tracked change in the document, its headers, footers and notes.
pub fn resolve(bytes:&[u8],accept:bool)->io::Result<Vec<u8>>{
    let mut zip=ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;let mut pkg=Package::read(&mut zip)?;let names:Vec<String>=pkg.names.iter().cloned().collect();
    for name in names{
        let stem=name.strip_prefix("word/").and_then(|n|n.strip_suffix(".xml")).unwrap_or("");
        if !(matches!(stem,"document"|"footnotes"|"endnotes")||stem.starts_with("header")||stem.starts_with("footer")){continue;}
        let Some(x)=part(&mut zip,&name)? else{continue};let y=resolve_xml(&x,accept)?;if y!=x{pkg.changed.insert(name,y.into_bytes());}
    }
    pkg.track_setting(false);pkg.write(&mut zip)
}
fn resolve_xml(xml:&str,accept:bool)->io::Result<String>{
    let parse=|x:&'_ str|->io::Result<()>{roxmltree::Document::parse(x).map(|_|()).map_err(invalid)};parse(xml)?;
    // Formatting revisions, innermost first.
    let mut x=xml.to_owned();
    for run in [true,false]{
        let d=roxmltree::Document::parse(&x).map_err(invalid)?;let mut edits=vec![];
        for n in d.descendants().filter(|n|w(*n).is_some_and(|v|v.ends_with("Change")&&(v=="rPrChange")==run)){
            let owner=n.parent().unwrap();let kind=w(owner).unwrap_or("");
            if accept||!n.has_children(){edits.push((n.range(),String::new()));continue;}
            let old=n.children().find(|c|c.is_element()&&w(*c)==Some(kind));let mut s:String=old.into_iter().flat_map(|o|o.children()).map(|c|&x[c.range()]).collect();
            // Parts the old properties do not record stay as they are.
            let keep:&[&str]=match kind{"pPr"=>&["rPr","sectPr"],"sectPr"=>&["headerReference","footerReference"],"rPr"=>&["ins","del","moveFrom","moveTo"],"trPr"=>&["ins","del"],"tcPr"=>&["cellIns","cellDel","cellMerge"],_=>&[]};
            let kept:String=owner.children().filter(|c|w(*c).is_some_and(|v|keep.contains(&v))).map(|c|&x[c.range()]).collect();
            if matches!(kind,"pPr"|"trPr"|"tcPr"){s.push_str(&kept);}else{s.insert_str(0,&kept);}
            if let Some((a,b))=shell(owner,owner){edits.push((a.end..b.start,s));}
        }
        let y=apply(&x,edits);x=y;
    }
    // Content. Paragraph marks are only noted here because they join paragraphs.
    let (drop,open)=if accept{(["del","moveFrom"],["ins","moveTo"])}else{(["ins","moveTo"],["del","moveFrom"])};
    let y={let d=roxmltree::Document::parse(&x).map_err(invalid)?;let mut edits=vec![];
        for n in d.descendants().filter(|n|n.is_element()){
            let Some(name)=w(n) else{continue};let parent=n.parent().and_then(w).unwrap_or("");
            if name.starts_with("moveFromRange")||name.starts_with("moveToRange"){edits.push((n.range(),String::new()));}
            else if name=="tr"&&row_mark(n,drop[0]){edits.push((n.range(),String::new()));}
            else if name=="tbl"&&child(n,"tr").is_some()&&n.children().filter(|r|w(*r)==Some("tr")).all(|r|row_mark(r,drop[0])){edits.push((n.range(),String::new()));}
            else if drop.contains(&name)&&parent=="rPr"&&n.ancestors().nth(2).and_then(w)==Some("pPr"){}
            else if drop.contains(&name)||open.contains(&name)&&(matches!(parent,"rPr"|"trPr")||!n.has_children()){edits.push((n.range(),String::new()));}
            else if open.contains(&name){if let Some((a,b))=shell(n,n){edits.push((a,String::new()));edits.push((b,String::new()));}}
            else if !accept&&matches!(name,"delText"|"delInstrText"){let r=n.range();let s=x[r.clone()].replace("w:delText","w:t").replace("w:delInstrText","w:instrText");edits.push((r,s));}
        }apply(&x,edits)};
    let d=roxmltree::Document::parse(&y).map_err(invalid)?;let mut edits:Vec<(Range<usize>,String)>=vec![];
    for first in d.descendants().filter(|n|w(*n)==Some("p")&&mark_has(*n,&drop)&&!n.prev_sibling_element().is_some_and(|p|w(p)==Some("p")&&mark_has(p,&drop))){
        let mut chain=vec![first];while mark_has(*chain.last().unwrap(),&drop){match chain.last().unwrap().next_sibling_element().filter(|n|w(*n)==Some("p")){Some(n)=>chain.push(n),None=>break}}
        let last=*chain.last().unwrap();let content=|p:Node|p.children().filter(|c|w(*c)!=Some("pPr")).map(|c|&y[c.range()]).collect::<String>();
        let text:String=chain.iter().map(|p|content(*p)).collect();let whole=first.range().start..last.range().end;
        if mark_has(last,&drop){
            // Nothing follows to join with. A cell or story still needs one paragraph.
            let alone=!first.parent().unwrap().children().any(|c|w(c)==Some("p")&&!chain.contains(&c));
            if text.is_empty()&&!alone{edits.push((whole,String::new()));continue;}
            // An emptied content control goes with its only paragraph.
            if text.is_empty()&&let Some(c)=first.ancestors().skip(1).take_while(|a|matches!(w(*a),Some("sdt"|"sdtContent"))).filter(|a|w(*a)==Some("sdt")).last()&&c.parent().is_some_and(|p|p.children().any(|x|w(x)==Some("p"))){edits.push((c.range(),String::new()));continue;}
        }
        let mut p=Props::new(&y,child(last,"pPr"),PPR);if let Some(r)=child(last,"pPr").and_then(|n|child(n,"rPr")){let mut m=Props::new(&y,Some(r),RPR);for v in drop{m.remove(v);}let s=m.finish("rPr");if s.is_empty(){p.remove("rPr");}else{p.put("rPr",s);}}
        edits.push((whole,format!("{}{}{text}</w:p>",open_tag(&y[last.range()]),p.finish("pPr"))));
    }
    let z=apply(&y,edits);parse(&z)?;Ok(z)
}
/// One tracked change in the main text.
#[derive(Debug,Clone,PartialEq,Eq)]pub struct Change{pub kind:&'static str,pub author:String,pub text:String}
/// Revision elements grouped the way a reader sees them; moves belong together.
fn grouped<'a>(d:&'a roxmltree::Document)->Vec<(Change,Vec<Node<'a,'a>>)>{
    let mut out:Vec<(Change,Vec<Node>)>=vec![];let mut moves:Option<usize>=None;
    for n in d.descendants().filter(|n|n.is_element()){
        let Some(name)=w(n) else{continue};let parent=n.parent().and_then(w).unwrap_or("");let author=n.attribute((W,"author")).unwrap_or("").to_owned();
        let text:String=n.descendants().filter(|t|matches!(w(*t),Some("t"|"delText"))).filter_map(|t|t.text()).collect();
        if name.starts_with("moveFrom")||name.starts_with("moveTo"){if let Some(i)=moves{out[i].1.push(n);if out[i].0.text.is_empty(){out[i].0.text=text;}}else{moves=Some(out.len());out.push((Change{kind:"Moved text",author,text},vec![n]));}continue;}
        let kind=match name{"ins"|"del"=>{let add=name=="ins";match parent{"rPr"=>if add{"New paragraph"}else{"Joined paragraphs"},"trPr"=>if add{"New table row"}else{"Deleted table row"},_=>if add{"Inserted"}else{"Deleted"}}},v if v.ends_with("Change")=>"Formatting",_=>continue};
        // Neighbouring pieces by the same person are one change.
        if matches!(kind,"Inserted"|"Deleted")&&let Some((c,v))=out.last_mut()&&c.kind==kind&&c.author==author&&v.last().and_then(|p|p.next_sibling_element())==Some(n){c.text.push_str(&text);v.push(n);continue;}
        out.push((Change{kind,author,text},vec![n]));
    }out
}
pub fn change_list(bytes:&[u8])->io::Result<Vec<Change>>{
    let mut zip=ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;let x=part(&mut zip,DOC)?.unwrap_or_default();let d=roxmltree::Document::parse(&x).map_err(invalid)?;Ok(grouped(&d).into_iter().map(|g|g.0).collect())
}
/// Accept or reject a single change. The others are renamed while the usual rules run.
pub fn resolve_one(bytes:&[u8],index:usize,accept:bool)->io::Result<Vec<u8>>{
    const HOLD:&str="RevisionOnHold";
    let mut zip=ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;let mut pkg=Package::read(&mut zip)?;let x=part(&mut zip,DOC)?.unwrap_or_default();if x.contains(HOLD){return Err(invalid("Unsupported revision markup"));}
    let held={let d=roxmltree::Document::parse(&x).map_err(invalid)?;let groups=grouped(&d);if index>=groups.len(){return Err(invalid("This change no longer exists"));}let mut edits=vec![];
        let mut hold=|n:Node|{let r=n.range();let raw=&x[r.clone()];let name_at=|s:&str|s.find(|c:char|c==':'||c==' '||c=='>'||c=='/').map_or(0,|i|if s.as_bytes()[i]==b':'{i+1}else{0});
            let a=r.start+1+name_at(&raw[1..]);edits.push((a..a,HOLD.to_owned()));if let Some(e)=raw.rfind("</").filter(|_|!raw.ends_with("/>")||n.has_children()){let b=r.start+e+2+name_at(&raw[e+2..]);edits.push((b..b,HOLD.to_owned()));}};
        for (i,(_,nodes)) in groups.iter().enumerate(){if i==index{continue;}for n in nodes{hold(*n);for t in n.descendants().filter(|t|matches!(w(*t),Some("delText"|"delInstrText"))){hold(t);}}}
        edits.sort_by_key(|e|e.0.start);edits.dedup_by(|a,b|a.0==b.0);apply(&x,edits)};
    let y=resolve_xml(&held,accept)?.replace(HOLD,"");roxmltree::Document::parse(&y).map_err(invalid)?;pkg.changed.insert(DOC.into(),y.into_bytes());pkg.write(&mut zip)
}
#[cfg(test)]#[test]fn single_changes_are_resolved_alone(){
    let p=|s:&str|format!(r#"<w:p>{s}</w:p>"#);let ins=|a:&str,t:&str|format!(r#"<w:ins w:id="1" w:author="{a}"><w:r><w:t>{t}</w:t></w:r></w:ins>"#);let del=|a:&str,t:&str|format!(r#"<w:del w:id="2" w:author="{a}"><w:r><w:delText>{t}</w:delText></w:r></w:del>"#);
    let body=format!("{}{}",p(&format!("<w:r><w:t>keep </w:t></w:r>{}{}",ins("Ana","one"),del("Ana","two"))),p(&format!("{}{}",ins("Bo","three"),del("Bo","four"))));
    let xml=format!(r#"<w:document xmlns:w="{W}"><w:body>{body}<w:sectPr/></w:body></w:document>"#);let mut z=zip::ZipWriter::new(Cursor::new(vec![]));use std::io::Write;let o=zip::write::SimpleFileOptions::default();
    for (n,t) in [("[Content_Types].xml",r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/></Types>"#),("_rels/.rels",r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>"#),(DOC,xml.as_str())]{z.start_file(n,o).unwrap();z.write_all(t.as_bytes()).unwrap();}let bytes=z.finish().unwrap().into_inner();
    let list=change_list(&bytes).unwrap();assert_eq!(list.iter().map(|c|(c.kind,c.author.as_str(),c.text.as_str())).collect::<Vec<_>>(),[("Inserted","Ana","one"),("Deleted","Ana","two"),("Inserted","Bo","three"),("Deleted","Bo","four")]);
    for i in 0..4{for accept in [true,false]{let out=resolve_one(&bytes,i,accept).unwrap();let left=change_list(&out).unwrap();let mut want=list.clone();want.remove(i);assert_eq!(left,want,"{i} {accept}");
        let x=part(&mut ZipArchive::new(Cursor::new(&out[..])).unwrap(),DOC).unwrap().unwrap();let kept=(list[i].kind=="Inserted")==accept;assert_eq!(x.contains(&format!("<w:t>{}</w:t>",list[i].text)),kept);assert!(!x.contains("Hold"));}}
}
/// Number of tracked insertions and deletions in the main text.
pub fn revisions(bytes:&[u8])->(usize,usize){
    let count=||->io::Result<(usize,usize)>{let mut zip=ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;let x=part(&mut zip,DOC)?.unwrap_or_default();let d=roxmltree::Document::parse(&x).map_err(invalid)?;
        let n=|a:&str,b:&str|d.descendants().filter(|n|w(*n)==Some(a)||w(*n)==Some(b)).count();Ok((n("ins","moveTo"),n("del","moveFrom")))};count().unwrap_or((0,0))
}
/// Whether the document asks editors to track changes.
pub fn wants_tracking(bytes:&[u8])->bool{
    let read=||->io::Result<bool>{let mut zip=ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;let x=part(&mut zip,"word/settings.xml")?.unwrap_or_default();if x.is_empty(){return Ok(false);}let d=roxmltree::Document::parse(&x).map_err(invalid)?;
        Ok(child(d.root_element(),"trackRevisions").is_some_and(|n|!matches!(n.attribute((W,"val")),Some("0"|"false"|"off"))))};read().unwrap_or(false)
}
fn related(a:&str,b:&str)->bool{
    if a==b{return true;}let (x,y)=(a.chars().count(),b.chars().count());if x.max(y)==0{return true;}
    let head=a.chars().zip(b.chars()).take_while(|(p,q)|p==q).count();let tail=a.chars().rev().zip(b.chars().rev()).take_while(|(p,q)|p==q).count().min(x.min(y)-head.min(x.min(y)));(head+tail)*2>=x.min(y)&&x.min(y)>0
}
fn row_similar(a:&Row,b:&Row)->bool{let t=|r:&Row|r.cells.iter().flat_map(|c|c.paragraphs.iter().map(shown)).collect::<Vec<_>>();let (a,b)=(t(a),t(b));let hits=a.iter().filter(|x|!x.is_empty()&&b.contains(x)).count();hits>0&&hits*2>=a.iter().filter(|x|!x.is_empty()).count()}
fn similar(a:&Table,b:&Table)->bool{a.rows.iter().any(|r|b.rows.iter().any(|q|row_similar(r,q)))}
fn open_tag(raw:&str)->String{
    let mut quote=None;for (i,c) in raw.char_indices(){match (quote,c){(None,'"'|'\'')=>quote=Some(c),(Some(q),c) if q==c=>quote=None,(None,'>')=>return format!("{}>",raw[..i].trim_end_matches('/').trim_end()),_=>{}}}"<w:p>".into()
}
/// Writes runs and containers, reusing the open one while its markup is unchanged.
#[derive(Default)]struct Pen{attrs:String,/// Other opening markup for controls whose text was changed.
    filled:HashMap<(usize,usize),String>,
    /// 0 plain, 1 tracked insertion, 2 tracked deletion.
    wrap:u8,open_wrap:u8,body:String,run:Option<String>,text:String,open:Vec<(usize,usize,bool)>,seen:HashSet<(usize,usize)>}
impl Pen{
    fn flush(&mut self){if !self.text.is_empty(){let t=std::mem::take(&mut self.text);let t=wt(&t);self.body.push_str(&if self.open_wrap==2{deleted_text(&t)}else{t});}}
    fn close_run(&mut self){self.flush();if self.run.take().is_some(){self.body.push_str(["</w:r>","</w:r></w:ins>","</w:r></w:del>"][self.open_wrap as usize]);self.open_wrap=0;}}
    fn run(&mut self,props:&str){if self.run.as_deref()==Some(props)&&self.wrap==self.open_wrap{return;}self.close_run();if self.wrap>0{let s=format!("<w:{} {}>",["","ins","del"][self.wrap as usize],self.attrs);self.body.push_str(&s);}self.open_wrap=self.wrap;self.body.push_str("<w:r>");self.body.push_str(props);self.run=Some(props.into());}
    fn raw(&mut self,s:&str){self.flush();self.body.push_str(s);}
    fn text(&mut self,s:&str){for c in s.chars(){match c{'\t'=>self.raw("<w:tab/>"),'\n'|'\u{b}'=>self.raw("<w:br/>"),'\u{c}'=>self.raw(r#"<w:br w:type="page"/>"#),c=>self.text.push(c)}}}
    fn pop(&mut self,xml:&str,sources:&[Source]){if let Some((p,c,written))=self.open.pop(){if written{self.body.push_str(&xml[sources[p].containers[c].close.clone()]);}}}
    fn path(&mut self,xml:&str,sources:&[Source],p:usize,path:&[usize],broken:&HashSet<(usize,usize)>){
        let want:Vec<_>=path.iter().map(|c|(p,*c)).filter(|k|!broken.contains(k)).collect();
        let shared=self.open.iter().zip(&want).take_while(|(a,b)|(a.0,a.1)==**b).count();
        if shared==self.open.len()&&shared==want.len(){return;}
        self.close_run();while self.open.len()>shared{self.pop(xml,sources);}
        for (p,c) in &want[shared..]{
            let node=&sources[*p].containers[*c];
            // Content controls and simple fields cannot be duplicated by a split.
            let write=self.seen.insert((*p,*c))||!matches!(w(node.node),Some("sdt"|"fldSimple"));
            if write{let own=self.filled.get(&(*p,*c)).cloned();self.body.push_str(own.as_deref().unwrap_or(&xml[node.open.clone()]));}self.open.push((*p,*c,write));
        }
    }
    fn finish(&mut self,xml:&str,sources:&[Source]){self.close_run();while !self.open.is_empty(){self.pop(xml,sources);}}
}
/// Remove range markers and field codes left without their other half by deletions.
fn tidy(before:&str,after:String)->io::Result<String>{
    fn orphans(xml:&str)->io::Result<(HashSet<String>,Vec<Range<usize>>,Vec<(String,Range<usize>)>)>{
        let d=roxmltree::Document::parse(xml).map_err(invalid)?;let mut ids=HashSet::new();let mut found=vec![];
        for (start,end) in [("bookmarkStart","bookmarkEnd"),("commentRangeStart","commentRangeEnd"),("permStart","permEnd"),("moveFromRangeStart","moveFromRangeEnd"),("moveToRangeStart","moveToRangeEnd")]{
            let get=|tag:&str|d.descendants().filter(|n|w(*n)==Some(tag)).filter_map(|n|Some((n.attribute((W,"id"))?.to_owned(),n.range()))).collect::<Vec<_>>();
            let (a,b)=(get(start),get(end));for (x,y) in [(&a,&b),(&b,&a)]{let other:HashSet<_>=y.iter().map(|v|&v.0).collect();for (id,r) in x{if !other.contains(id){let key=format!("{start}/{id}");ids.insert(key.clone());found.push((key,r.clone()));}}}
        }
        let mut stack:Vec<Vec<Range<usize>>>=vec![];let mut fields=vec![];
        for n in d.descendants().filter(|n|n.is_element()&&!n.ancestors().any(|a|matches!(w(a),Some("txbxContent")))){match (w(n),n.attribute((W,"fldCharType"))){
            (Some("fldChar"),Some("begin"))=>stack.push(vec![n.range()]),(Some("fldChar"),Some("end"))=>if stack.pop().is_none(){fields.push(n.range());},
            (Some("fldChar"),_)|(Some("instrText"),_)=>match stack.last_mut(){Some(v)=>v.push(n.range()),None=>fields.push(n.range())},_=>{}}}
        fields.extend(stack.into_iter().flatten());Ok((ids,fields,found))
    }
    let (known,bad_fields,_)=orphans(before)?;let (_,fields,found)=orphans(&after)?;
    let mut edits:Vec<_>=found.into_iter().filter(|(k,_)|!known.contains(k)).map(|(_,r)|(r,String::new())).collect();
    if bad_fields.is_empty(){edits.extend(fields.into_iter().map(|r|(r,String::new())));}
    Ok(if edits.is_empty(){after}else{apply(&after,edits)})
}
#[cfg(test)]#[path="preserve_tests.rs"] pub mod tests;

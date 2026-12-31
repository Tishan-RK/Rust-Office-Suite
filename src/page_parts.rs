use std::{io::{self,Read}};
use zip::ZipArchive;
use super::{W,esc};
const REL:&str="http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG:&str="http://schemas.openxmlformats.org/package/2006/relationships";
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub enum Numbering{#[default] None,Page,PageOfTotal}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub enum PartAlign{Left,#[default] Center,Right}
#[derive(Clone,Debug,Default,PartialEq,Eq)]pub struct PageParts{pub header:String,pub footer:String,pub watermark:String,pub numbering:Numbering,pub header_align:PartAlign,pub footer_align:PartAlign,/// Headers and footers with any content; the sections name them by number, counted from 1.
    pub pool:Vec<std::sync::Arc<super::Document>>,/// Even pages have their own.
    pub even:bool,/// The file has some that cannot be shown.
    pub locked:bool}
impl PageParts{
 pub fn has_header(&self)->bool{!self.header.is_empty()||!self.watermark.is_empty()}
 pub fn has_footer(&self)->bool{!self.footer.is_empty()||self.numbering!=Numbering::None}
 pub fn footer_label(&self,page:usize,total:usize)->String{let suffix=match self.numbering{Numbering::None=>String::new(),Numbering::Page=>format!("Page {page}"),Numbering::PageOfTotal=>format!("Page {page} of {total}")};if self.footer.is_empty(){suffix}else if suffix.is_empty(){self.footer.clone()}else{format!("{}  |  {suffix}",self.footer)}}
 pub fn validate(&self)->io::Result<()>{if !matches!(self.watermark.as_str(),""|"DRAFT"|"CONFIDENTIAL"|"SAMPLE"|"DO NOT COPY"){return Err(bad("Unsupported watermark."));}if [&self.header,&self.footer].iter().any(|s|s.encode_utf16().count()>200||s.chars().any(|c|c.is_control())){Err(bad("Headers and footers must be single lines of up to 200 characters."))}else{Ok(())}}
}
fn bad(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn read_xml<R:Read+io::Seek>(zip:&mut ZipArchive<R>,name:&str)->io::Result<String>{let mut entry=zip.by_name(name).map_err(io::Error::other)?;if entry.size()>512*1024{return Err(bad("Page part exceeds import limit"));}let mut xml=String::new();entry.by_ref().take(512*1024+1).read_to_string(&mut xml)?;if xml.len()>512*1024{return Err(bad("Page part exceeds import limit"));}Ok(xml)}
pub fn read<R:Read+io::Seek>(zip:&mut ZipArchive<R>,document:&str)->io::Result<PageParts>{
 let root=roxmltree::Document::parse(document).map_err(io::Error::other)?;let sections:Vec<_>=root.descendants().filter(|n|n.has_tag_name((W,"sectPr"))).collect();
 let mut result=PageParts::default();if sections.is_empty(){return Ok(result);}
 // A section without its own headers shows those of the one before.
 let mut shown=std::collections::BTreeMap::new();let mut all=vec![];for s in &sections{for n in s.children().filter(|n|n.has_tag_name((W,"headerReference"))||n.has_tag_name((W,"footerReference"))){shown.insert((n.tag_name().name(),n.attribute((W,"type")).unwrap_or("default")),(n.attribute((REL,"id")),n));}all.push(shown.iter().map(|(k,v)|(*k,v.0)).collect::<Vec<_>>());}
 if all.iter().any(|v|*v!=all[0]){return Err(bad("Multiple sections with different headers or footers are not supported."));}
 let references:Vec<_>=shown.values().map(|v|v.1).collect();
 if references.is_empty(){return Ok(result)}if sections.iter().flat_map(|s|s.children()).any(|n|n.has_tag_name((W,"titlePg"))&&!matches!(n.attribute((W,"val")),Some("0"|"false"|"off"))){return Err(bad("Different first-page headers/footers are not supported."));}
 let rel_xml=read_xml(zip,"word/_rels/document.xml.rels")?;let rels=roxmltree::Document::parse(&rel_xml).map_err(io::Error::other)?;
 for reference in references{
  if reference.attribute((W,"type"))!=Some("default"){return Err(bad("Different first-page or even-page headers/footers are not supported."));}
  let header=reference.has_tag_name((W,"headerReference"));let kind=if header{"header"}else{"footer"};let expected=format!("{REL}/{kind}");
  let id=reference.attribute((REL,"id")).ok_or_else(||bad("Page part has no relationship"))?;
  let rel=rels.descendants().find(|n|n.has_tag_name((PKG,"Relationship"))&&n.attribute("Id")==Some(id)&&n.attribute("Type")==Some(&expected)&&n.attribute("TargetMode")!=Some("External")).ok_or_else(||bad("Missing page part relationship"))?;
  let target=rel.attribute("Target").ok_or_else(||bad("Page part has no target"))?;
  let target=target.strip_prefix("/word/").unwrap_or(target);
  if target.contains(['/', '\\', ':'])||!target.ends_with(".xml"){return Err(bad("Invalid page part target"));}
  let xml=read_xml(zip,&format!("word/{target}"))?;let doc=roxmltree::Document::parse(&xml).map_err(io::Error::other)?;
  let top=doc.root_element();if !top.has_tag_name((W,if header{"hdr"}else{"ftr"})){return Err(bad("Invalid page part root"));}
  let picts:Vec<_>=top.descendants().filter(|n|n.has_tag_name((W,"pict"))).collect();
  if !picts.is_empty(){if !header||picts.len()!=1{return Err(bad("Unsupported page-part picture."));}let pict=picts[0];let shapes:Vec<_>=pict.descendants().filter(|n|n.has_tag_name(("urn:schemas-microsoft-com:vml","shape"))).collect();if shapes.len()!=1||shapes[0].attribute("id")!=Some("RustOfficeWatermark"){return Err(bad("External watermarks are not supported."));}result.watermark=shapes[0].descendants().find(|n|n.has_tag_name(("urn:schemas-microsoft-com:vml","textpath"))).and_then(|n|n.attribute("string")).ok_or_else(||bad("Missing watermark text"))?.into();}
  if top.descendants().any(|n|n.has_tag_name((W,"drawing"))||n.has_tag_name((W,"tbl"))||n.has_tag_name((W,"object"))){return Err(bad("Page-part pictures, objects and tables are not supported."));}
  let pars:Vec<_>=top.children().filter(|n|n.has_tag_name((W,"p"))).collect();if pars.len()>1{return Err(bad("Multi-paragraph headers or footers are not supported."));}
  let align=match pars.first().and_then(|p|p.children().find(|n|n.has_tag_name((W,"pPr")))).and_then(|n|n.children().find(|n|n.has_tag_name((W,"jc")))).and_then(|n|n.attribute((W,"val"))){Some("center")=>PartAlign::Center,Some("right"|"end")=>PartAlign::Right,_=>PartAlign::Left};let mut text=String::new();let mut fields=Vec::new();let mut complex=false;let mut instr=String::new();for n in top.descendants().filter(|n|n.is_element()){
   if n.has_tag_name((W,"fldSimple")){fields.push(n.attribute((W,"instr")).unwrap_or("").trim().to_owned());}
   if n.has_tag_name((W,"fldChar")){match n.attribute((W,"fldCharType")){Some("begin")=>{complex=true;instr.clear();},Some("separate")=>{},Some("end")=>{fields.push(instr.trim().to_owned());complex=false;},_=>{}}}
   if n.has_tag_name((W,"instrText"))&&complex{instr.push_str(n.text().unwrap_or(""));}
   if n.has_tag_name((W,"t"))&&!complex&&!n.ancestors().any(|a|a.has_tag_name((W,"fldSimple"))){text.push_str(n.text().unwrap_or(""));}
  }
  if complex{return Err(bad("Incomplete page field"));}
  if !fields.is_empty(){
   if header{return Err(bad("Page numbering in headers is not supported."));}
   let keys:Vec<_>=fields.iter().map(|f|f.split_whitespace().next().unwrap_or("").to_ascii_uppercase()).collect();
   result.numbering=match keys.iter().map(String::as_str).collect::<Vec<_>>().as_slice(){["PAGE"]=>Numbering::Page,["PAGE","NUMPAGES"]=>Numbering::PageOfTotal,_=>return Err(bad("Unsupported footer fields"))};
   let suffix=if result.numbering==Numbering::PageOfTotal{"Page  of "}else{"Page "};
   if let Some(t)=text.strip_suffix(suffix){text=t.trim_end().trim_end_matches('|').trim_end().to_owned();}
   else if result.numbering==Numbering::PageOfTotal&&text.trim()=="of"{text.clear();}
  }
  if header{result.header=text;result.header_align=align;}else{result.footer=text;result.footer_align=align;}
 }
 result.validate()?;Ok(result)
}
pub fn references(p:&PageParts)->String{let mut s=String::new();if p.has_header(){s.push_str(r#"<w:headerReference w:type="default" r:id="rIdHeader"/>"#);}if p.has_footer(){s.push_str(r#"<w:footerReference w:type="default" r:id="rIdFooter"/>"#);}s}
pub fn types(base:&str,p:&PageParts)->String{let mut s=base.trim_end_matches("</Types>").to_owned();if p.has_header(){s.push_str(r#"<Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/>"#);}if p.has_footer(){s.push_str(r#"<Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/>"#);}s.push_str("</Types>");s}
pub fn relationships(base:&str,p:&PageParts)->String{let mut s=base.trim_end_matches("</Relationships>").to_owned();if p.has_header(){s.push_str(&format!(r#"<Relationship Id="rIdHeader" Type="{REL}/header" Target="header1.xml"/>"#));}if p.has_footer(){s.push_str(&format!(r#"<Relationship Id="rIdFooter" Type="{REL}/footer" Target="footer1.xml"/>"#));}s.push_str("</Relationships>");s}
pub fn xml(p:&PageParts,header:bool)->String{
 let kind=if header{"hdr"}else{"ftr"};let text=if header{&p.header}else{&p.footer};let align=match if header{p.header_align}else{p.footer_align}{PartAlign::Left=>"left",PartAlign::Center=>"center",PartAlign::Right=>"right"};
 let mut s=format!(r#"<w:{kind} xmlns:w="{W}" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="{align}"/></w:pPr>"#);
 let run=|text:&str|format!(r#"<w:r><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:sz w:val="20"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,esc(text));
 let field=|instr:&str|format!(r#"<w:fldSimple w:instr="{instr}">{}</w:fldSimple>"#,run("1"));
 if header&&!p.watermark.is_empty(){s.push_str(&format!(r##"<w:r><w:pict><v:shapetype id="RustOfficeTextShape" coordsize="21600,21600" o:spt="136" adj="10800" path="m@7,l@8,m@5,21600l@6,21600e"><v:formulas><v:f eqn="sum #0 0 10800"/><v:f eqn="prod #0 2 1"/><v:f eqn="sum 21600 0 @1"/><v:f eqn="sum 0 0 @2"/><v:f eqn="sum 21600 0 @3"/><v:f eqn="if @0 @3 0"/><v:f eqn="if @0 21600 @1"/><v:f eqn="if @0 0 @2"/><v:f eqn="if @0 @4 21600"/></v:formulas><v:path textpathok="t"/><v:textpath on="t" fitshape="t"/></v:shapetype><v:shape id="RustOfficeWatermark" type="#RustOfficeTextShape" style="position:absolute;width:415pt;height:80pt;rotation:315;z-index:-251654144;mso-position-horizontal:center;mso-position-horizontal-relative:page;mso-position-vertical:center;mso-position-vertical-relative:page" fillcolor="#d9d9d9" stroked="f"><v:fill opacity=".45"/><v:textpath style="font-family:Calibri;font-size:1pt" string="{}"/></v:shape></w:pict></w:r>"##,esc(&p.watermark)));}
 s.push_str(&run(text));if !header&&p.numbering!=Numbering::None{if !text.is_empty(){s.push_str(&run("  |  "));}s.push_str(&run("Page "));s.push_str(&field("PAGE"));if p.numbering==Numbering::PageOfTotal{s.push_str(&run(" of "));s.push_str(&field("NUMPAGES"));}}
 s.push_str(&format!("</w:p></w:{kind}>"));s
}

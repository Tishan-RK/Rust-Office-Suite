use super::{W,esc,invalid};
use std::{io,collections::HashMap};
const REL:&str="http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const BASE:&str="application/vnd.openxmlformats-officedocument.wordprocessingml";
const TAGS:[(&str,&str,&str);3]=[("Footnote","footnote","footnotes"),("Endnote","endnote","endnotes"),("Comment","comment","comments")];
pub(super) struct NoteParts{pub xml:String,pub parts:Vec<(&'static str,String)>}
pub(super) fn export(xml:&str)->io::Result<NoteParts>{
 let doc=roxmltree::Document::parse(xml).map_err(invalid)?;let mut changes=vec![];let mut notes:[Vec<String>;3]=std::array::from_fn(|_|vec![]);
 for n in doc.descendants().filter(|n|n.has_tag_name((W,"t"))){
  let text=n.text().unwrap_or("");let mut rest=text;let mut content=String::new();let mut changed=false;
  let emit=|out:&mut String,t:&str|{if !t.is_empty(){out.push_str(&format!("<w:t xml:space=\"preserve\">{}</w:t>",esc(t)));}};
  loop{let Some((at,k))=TAGS.iter().enumerate().filter_map(|(i,(label,_,_))|rest.find(&format!("[[{label}: ")).map(|p|(p,i))).min()else{break};
   emit(&mut content,&rest[..at]);let start=at+TAGS[k].0.len()+4;let tail=&rest[start..];let end=tail.find("]]").ok_or_else(||invalid("Close the note marker with ]] and keep the note in a single text style."))?;
   let value=&tail[..end];if value.is_empty()||value.len()>16000||notes[k].len()>=200||value.contains("[[")||n.ancestors().any(|a|a.has_tag_name((W,"hyperlink"))){return Err(invalid("Note is empty, too long, nested, linked or exceeds note limit."));}
   notes[k].push(value.to_owned());let id=notes[k].len();let tag=TAGS[k].1;content.push_str(&format!("<w:{tag}Reference w:id=\"{id}\"/>"));rest=&tail[end+2..];changed=true;
  }
  if changed{emit(&mut content,rest);changes.push((n.range(),content));}
 }
 let mut body=xml.to_owned();for (r,v) in changes.into_iter().rev(){body.replace_range(r,&v);}
 let mut parts=vec![];
 for (k,list) in notes.iter().enumerate(){if list.is_empty(){continue;}let(_,tag,plural)=TAGS[k];let mut s=format!("<w:{plural} xmlns:w=\"{W}\">");
  if k<2 {for(id,kind,inside)in [(-1,"separator","separator"),(0,"continuationSeparator","continuationSeparator")]{s.push_str(&format!("<w:{tag} w:type=\"{kind}\" w:id=\"{id}\"><w:p><w:r><w:{inside}/></w:r></w:p></w:{tag}>"));}}
  for (i,note) in list.iter().enumerate(){let id=i+1;if k==2{s.push_str(&format!("<w:comment w:id=\"{id}\" w:author=\"Rust Office\" w:initials=\"RO\"><w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p></w:comment>",esc(note)));}else{s.push_str(&format!("<w:{tag} w:id=\"{id}\"><w:p><w:r><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr><w:{tag}Ref/></w:r><w:r><w:t xml:space=\"preserve\"> {}</w:t></w:r></w:p></w:{tag}>",esc(note)));}}
  s.push_str(&format!("</w:{plural}>"));parts.push((plural,s));
 }Ok(NoteParts{xml:body,parts})
}
impl NoteParts{
 pub fn types(&self,base:&str)->String{let mut s=base.trim_end_matches("</Types>").to_owned();for (name,_)in &self.parts{s.push_str(&format!("<Override PartName=\"/word/{name}.xml\" ContentType=\"{BASE}.{name}+xml\"/>"));}s.push_str("</Types>");s}
 pub fn rels(&self,base:&str)->String{let mut s=base.trim_end_matches("</Relationships>").to_owned();for(name,_)in &self.parts{s.push_str(&format!("<Relationship Id=\"rIdNotes{name}\" Type=\"{REL}/{name}\" Target=\"{name}.xml\"/>"));}s.push_str("</Relationships>");s}
}
pub(super) fn import(xml:&str,mut read:impl FnMut(&str)->io::Result<String>)->io::Result<String>{
 let doc=roxmltree::Document::parse(xml).map_err(invalid)?;
 if doc.descendants().any(|n|n.tag_name().namespace()==Some(W)&&matches!(n.tag_name().name(),"ins"|"del"|"moveFrom"|"moveTo"|"rPrChange"|"pPrChange"|"tblPrChange"|"tcPrChange"|"trPrChange"|"sectPrChange"|"numberingChange"|"cellIns"|"cellDel"|"cellMerge"|"moveFromRangeStart"|"moveToRangeStart"|"commentRangeStart"|"commentRangeEnd")){return Err(invalid("Tracked changes or ranged comments are not supported. Open the original in an editor that preserves revisions."));}
 let mut changes=vec![];
 for (label,tag,plural) in TAGS{
  let reference=format!("{tag}Reference");let refs:Vec<_>=doc.descendants().filter(|n|n.has_tag_name((W,reference.as_str()))).collect();if refs.is_empty(){continue;}if refs.len()>200{return Err(invalid("Too many notes."));}
  let part=read(plural)?;let pd=roxmltree::Document::parse(&part).map_err(invalid)?;let mut map=HashMap::new();
  for n in pd.root_element().children().filter(|n|n.has_tag_name((W,tag))&&n.attribute((W,"type")).is_none()){
   let id=n.attribute((W,"id")).ok_or_else(||invalid("Missing note ID"))?;let paras:Vec<_>=n.children().filter(|p|p.has_tag_name((W,"p"))).collect();
   if paras.len()!=1||n.descendants().any(|c|c.tag_name().namespace()==Some(W)&&matches!(c.tag_name().name(),"drawing"|"tbl"|"hyperlink"|"object"|"pict"|"br"|"tab"|"ins"|"del")){return Err(invalid("Complex notes are not supported; preserve the original."));}
   if tag=="comment"&&n.attribute((W,"author"))!=Some("Rust Office"){return Err(invalid("External comment authorship cannot be preserved."));}
   let mut text=n.descendants().filter(|c|c.has_tag_name((W,"t"))).filter_map(|c|c.text()).collect::<String>();if tag!="comment"&&text.starts_with(' '){text.remove(0);}if text.is_empty()||text.contains("]]")||text.contains("[[")||text.len()>16000{return Err(invalid("Unsupported note text."));}map.insert(id,text);
  }
  let mut used=std::collections::HashSet::new();for n in refs{let id=n.attribute((W,"id")).ok_or_else(||invalid("Missing note reference ID"))?;if !used.insert(id){return Err(invalid("Repeated note references are not supported."));}let text=map.get(id).ok_or_else(||invalid("Missing note content"))?;changes.push((n.range(),format!("<w:t xml:space=\"preserve\">[[{label}: {}]]</w:t>",esc(text))));}
 }
 changes.sort_by_key(|(r,_)|r.start);let mut output=xml.to_owned();for (r,v)in changes.into_iter().rev(){output.replace_range(r,&v);}Ok(output)
}
#[cfg(test)]#[test]fn note_parts_roundtrip(){let xml=format!("<w:document xmlns:w=\"{W}\"><w:body><w:p><w:r><w:t>Text [[Footnote: A &amp; B]] [[Comment: Review]] [[Endnote: End]]</w:t></w:r></w:p></w:body></w:document>");let n=export(&xml).unwrap();assert!(n.xml.contains("w:footnoteReference"));assert_eq!(n.parts.len(),3);let out=import(&n.xml,|name|Ok(n.parts.iter().find(|(k,_)|*k==name).unwrap().1.clone())).unwrap();assert!(out.contains("[[Footnote: A &amp; B]]")&&out.contains("[[Comment: Review]]")&&out.contains("[[Endnote: End]]"));}

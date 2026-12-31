//! An Office Open XML file as its parts. Whatever the program does not know stays
//! in here untouched and is written back with everything else.
use std::{collections::{BTreeMap,BTreeSet,HashMap},io::{self,Read,Write},sync::Arc,sync::atomic::{AtomicU64,Ordering}};
use crate::docx::esc;
pub const RELS:&str="http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG:&str="http://schemas.openxmlformats.org/package/2006/relationships";
pub const HEAD:&str=r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
pub fn bad(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
#[derive(Clone,Debug,PartialEq)]pub struct Rel{pub id:String,/// The whole type.
    pub kind:String,/// Full part name, or the address of something outside.
    pub target:String,pub outside:bool}
impl Rel{pub fn is(&self,kind:&str)->bool{self.kind.rsplit('/').next()==Some(kind)}}
#[derive(Clone,Debug,Default)]pub struct Pack{pub id:u64,pub parts:BTreeMap<String,Arc<Vec<u8>>>,/// Content types by ending and by part.
    pub endings:BTreeMap<String,String>,pub types:BTreeMap<String,String>}
/// A part name relative to the folder of another part.
fn resolve(from:&str,to:&str)->String{if let Some(t)=to.strip_prefix('/'){return t.to_owned();}let mut v:Vec<&str>=from.split('/').collect();v.pop();for p in to.split('/'){match p{".."=>{v.pop();},"."|""=>{},p=>v.push(p)}}v.join("/")}
pub fn rels_name(part:&str)->String{match part.rfind('/'){Some(i)=>format!("{}/_rels/{}.rels",&part[..i],&part[i+1..]),None=>format!("_rels/{part}.rels")}}
fn next_id()->u64{static N:AtomicU64=AtomicU64::new(1);N.fetch_add(1,Ordering::Relaxed)}
impl Pack{
    pub fn new()->Self{Self{id:next_id(),..Self::default()}}
    pub fn open(bytes:&[u8])->io::Result<Self>{
        let mut z=zip::ZipArchive::new(io::Cursor::new(bytes)).map_err(|_|bad("This file is damaged, or protected with a password."))?;if z.len()>20_000{return Err(bad("This file has too many parts."));}
        let mut p=Self::new();let mut total=0u64;for i in 0..z.len(){let f=z.by_index(i).map_err(io::Error::other)?;if f.is_dir(){continue;}let name=f.name().replace('\\',"/").trim_start_matches('/').to_owned();if name.split('/').any(|s|s==".."){return Err(bad("This file has an invalid part name."));}
            let mut v=vec![];f.take(400_000_001).read_to_end(&mut v).map_err(|_|bad("This file is damaged."))?;total+=v.len() as u64;if total>400_000_000{return Err(bad("This file is too large."));}
            if name=="[Content_Types].xml"{let t=text(&v)?;let d=parse(&t)?;for n in d.root_element().children(){match n.tag_name().name(){"Default"=>{if let (Some(e),Some(c))=(n.attribute("Extension"),n.attribute("ContentType")){p.endings.insert(e.to_lowercase(),c.into());}},"Override"=>{if let (Some(e),Some(c))=(n.attribute("PartName"),n.attribute("ContentType")){p.types.insert(e.trim_start_matches('/').into(),c.into());}},_=>{}}}}else{p.parts.insert(name,Arc::new(v));}}
        if p.endings.is_empty()&&p.types.is_empty(){return Err(bad("This is not an Office file."));}Ok(p)
    }
    pub fn bytes(&self)->io::Result<Vec<u8>>{
        let mut z=zip::ZipWriter::new(io::Cursor::new(Vec::new()));let o=zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);let kept=zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let mut t=format!(r#"{HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#);for (e,c) in &self.endings{t+=&format!(r#"<Default Extension="{}" ContentType="{}"/>"#,esc(e),esc(c));}for (e,c) in &self.types{if self.parts.contains_key(e){t+=&format!(r#"<Override PartName="/{}" ContentType="{}"/>"#,esc(e),esc(c));}}t+="</Types>";
        z.start_file("[Content_Types].xml",o).map_err(io::Error::other)?;z.write_all(t.as_bytes())?;
        for (n,d) in &self.parts{let packed=matches!(n.rsplit('.').next(),Some("png"|"jpg"|"jpeg"|"mp4"|"m4v"|"mp3"|"xlsx"|"docx"|"pptx"));z.start_file(n.as_str(),if packed{kept}else{o}).map_err(io::Error::other)?;z.write_all(d)?;}
        Ok(z.finish().map_err(io::Error::other)?.into_inner())
    }
    pub fn text(&self,part:&str)->io::Result<String>{text(self.parts.get(part).ok_or_else(||bad("A part of this file is missing."))?)}
    pub fn put(&mut self,part:&str,data:impl Into<Vec<u8>>){self.parts.insert(part.into(),Arc::new(data.into()));}
    pub fn typed(&mut self,part:&str,kind:&str,data:impl Into<Vec<u8>>){self.put(part,data);self.types.insert(part.into(),kind.into());}
    pub fn rels(&self,part:&str)->Vec<Rel>{
        let Some(t)=self.parts.get(&rels_name(part)).and_then(|b|text(b).ok()) else{return vec![]};let Ok(d)=parse(&t) else{return vec![]};
        d.root_element().children().filter(|n|n.is_element()).filter_map(|n|{let outside=n.attribute("TargetMode")==Some("External");let to=n.attribute("Target")?;Some(Rel{id:n.attribute("Id")?.into(),kind:n.attribute("Type")?.into(),target:if outside{to.into()}else{resolve(part,to)},outside})}).collect()
    }
    pub fn set_rels(&mut self,part:&str,list:&[Rel]){
        let name=rels_name(part);if list.is_empty(){self.parts.remove(&name);return;}
        let up=part.matches('/').count();let mut t=format!(r#"{HEAD}<Relationships xmlns="{PKG}">"#);for r in list{t+=&format!(r#"<Relationship Id="{}" Type="{}" Target="{}"{}/>"#,esc(&r.id),esc(&r.kind),esc(&if r.outside{r.target.clone()}else{shortest(part,up,&r.target)}),if r.outside{r#" TargetMode="External""#}else{""});}self.put(&name,t+"</Relationships>");
    }
    /// A free name like `ppt/slides/slide7.xml`.
    pub fn free(&self,before:&str,after:&str)->String{(1..).map(|i|format!("{before}{i}{after}")).find(|n|!self.parts.contains_key(n)).unwrap()}
    pub fn kind_of(&self,part:&str)->String{self.types.get(part).or_else(||part.rsplit('.').next().and_then(|e|self.endings.get(&e.to_lowercase()))).cloned().unwrap_or_default()}
    /// Another copy of a part with the parts it uses, except pictures and what is listed.
    pub fn copy(&mut self,part:&str)->Option<String>{
        let data=self.parts.get(part)?.clone();let kind=self.types.get(part).cloned();let dot=part.rfind('.').unwrap_or(part.len());let base=part[..dot].trim_end_matches(|c:char|c.is_ascii_digit());let name=self.free(base,&part[dot..]);self.parts.insert(name.clone(),data);if let Some(k)=kind{self.types.insert(name.clone(),k);}
        let mut r=self.rels(part);for r in r.iter_mut().filter(|r|!r.outside&&!["image","slideLayout","slideMaster","theme","video","audio","media","slide"].iter().any(|k|r.is(k))){if let Some(n)=self.copy(&r.target){r.target=n;}}self.set_rels(&name,&r);Some(name)
    }
    /// Everything that can be reached from the start of the file.
    pub fn reached(&self)->BTreeSet<String>{let mut seen=BTreeSet::new();let mut open:Vec<String>=self.rels("").into_iter().filter(|r|!r.outside).map(|r|r.target).collect();while let Some(p)=open.pop(){if !self.parts.contains_key(&p)||!seen.insert(p.clone()){continue;}open.extend(self.rels(&p).into_iter().filter(|r|!r.outside).map(|r|r.target));}seen}
    /// Drop parts that nothing uses any more. What was already unused in the original stays.
    pub fn sweep(&mut self,before:&BTreeSet<String>){let now=self.reached();let gone:Vec<String>=self.parts.keys().filter(|n|!n.ends_with(".rels")&&!now.contains(*n)&&before.contains(*n)).cloned().collect();for n in gone{self.parts.remove(&n);self.parts.remove(&rels_name(&n));self.types.remove(&n);}}
}
fn shortest(part:&str,up:usize,to:&str)->String{let a:Vec<&str>=part.split('/').collect();let b:Vec<&str>=to.split('/').collect();let same=a[..up].iter().zip(&b).take_while(|(x,y)|x==y).count().min(b.len()-1);let mut s="../".repeat(up-same);s+=&b[same..].join("/");s}
pub fn text(b:&[u8])->io::Result<String>{if b.starts_with(&[0xff,0xfe])||b.starts_with(&[0xfe,0xff]){let le=b[0]==0xff;return String::from_utf16(&b[2..].chunks_exact(2).map(|c|if le{u16::from_le_bytes([c[0],c[1]])}else{u16::from_be_bytes([c[0],c[1]])}).collect::<Vec<_>>()).map_err(io::Error::other);}String::from_utf8(b.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(b).to_vec()).map_err(|_|bad("This file has text that cannot be read."))}
/// Files of the strict kind use other names for the same things.
pub fn usual(p:&mut Pack){
    let strict=p.parts.iter().any(|(n,b)|n.ends_with(".xml")&&b.windows(20).take(3000).any(|w|w==b"purl.oclc.org/ooxml/"));if !strict{return;}
    let names:Vec<String>=p.parts.keys().filter(|n|n.ends_with(".xml")||n.ends_with(".rels")).cloned().collect();
    for n in names{let Ok(t)=p.text(&n) else{continue};let t=t.replace("http://purl.oclc.org/ooxml/officeDocument/relationships",RELS).replace("http://purl.oclc.org/ooxml/presentationml/main","http://schemas.openxmlformats.org/presentationml/2006/main").replace("http://purl.oclc.org/ooxml/spreadsheetml/main","http://schemas.openxmlformats.org/spreadsheetml/2006/main").replace("http://purl.oclc.org/ooxml/drawingml/","http://schemas.openxmlformats.org/drawingml/2006/").replace(r#" conformance="strict""#,"");p.put(&n,t);}
}
pub fn parse(t:&str)->io::Result<roxmltree::Document<'_>>{roxmltree::Document::parse(t).map_err(|e|bad(&format!("A part of this file cannot be read ({e}).")))}
/// Relationships of a part that is being written.
pub struct Links{pub part:String,pub list:Vec<Rel>}
impl Links{
    pub fn add(&mut self,kind:&str,target:&str,outside:bool)->String{let kind=if kind.contains("://"){kind.to_owned()}else{format!("{RELS}/{kind}")};if let Some(r)=self.list.iter().find(|r|r.kind==kind&&r.target==target&&r.outside==outside){return r.id.clone();}let used:HashMap<&str,()>=self.list.iter().map(|r|(r.id.as_str(),())).collect();let id=(1..).map(|i|format!("rId{i}")).find(|i|!used.contains_key(i.as_str())).unwrap();self.list.push(Rel{id:id.clone(),kind,target:target.into(),outside});id}
}
#[cfg(test)]mod tests{use super::*;
    #[test]fn parts_relations_and_unused_parts(){
        let mut p=Pack::new();p.endings.insert("rels".into(),"application/vnd.openxmlformats-package.relationships+xml".into());p.endings.insert("xml".into(),"application/xml".into());
        p.typed("a/one.xml","x/one","<a/>");p.put("a/b/two.xml","<b/>");p.put("a/c/three.xml","<c/>");let r=|k:&str,t:&str|Rel{id:format!("r{k}"),kind:format!("{RELS}/{k}"),target:t.into(),outside:false};
        p.set_rels("",&[r("main","a/one.xml")]);p.set_rels("a/one.xml",&[r("two","a/b/two.xml")]);p.set_rels("a/b/two.xml",&[r("three","a/c/three.xml")]);assert!(p.text("a/b/_rels/two.xml.rels").unwrap().contains(r#"Target="../c/three.xml""#));
        let mut q=Pack::open(&p.bytes().unwrap()).unwrap();assert_eq!(q.parts,p.parts);assert_eq!(q.types,p.types);assert_eq!(q.rels("a/b/two.xml")[0].target,"a/c/three.xml");
        let before=q.reached();assert_eq!(before.len(),3);let c=q.copy("a/b/two.xml").unwrap();assert_eq!(q.rels(&c)[0].target,"a/c/three1.xml");q.parts.remove(&c);q.set_rels("a/one.xml",&[]);q.sweep(&before);assert!(!q.parts.contains_key("a/b/two.xml")&&!q.parts.contains_key("a/c/three.xml"));
        assert!(Pack::open(b"nothing").is_err());
    }
}

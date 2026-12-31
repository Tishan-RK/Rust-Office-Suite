use std::{collections::HashMap,io::{self,Read},fmt::Write as _};
use zip::ZipArchive;
pub const MAX_PNG:usize=4*1024*1024;
pub const MAX_TOTAL:usize=32*1024*1024;pub const MAX_COUNT:usize=500;
const REL:&str="http://schemas.openxmlformats.org/officeDocument/2006/relationships";
fn bad(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
impl std::fmt::Debug for Image{fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{write!(f,"Image({} bytes {:016x}, {}x{}, {:?})",self.png.len(),self.png.iter().fold(0xcbf29ce484222325u64,|h,b|(h^*b as u64).wrapping_mul(0x100000001b3)),self.width,self.height,self.object)}}
#[derive(Clone,PartialEq,Eq)]pub struct Image{pub png:Vec<u8>,pub width:i32,pub height:i32,
    /// What the picture shows, when it can be edited as an object.
    pub object:Option<std::sync::Arc<crate::objects::Object>>}
pub fn dimensions(png:&[u8])->io::Result<(u32,u32)>{
 if png.len()<33||png.len()>MAX_PNG||&png[..8]!=b"\x89PNG\r\n\x1a\n"||&png[12..16]!=b"IHDR"||u32::from_be_bytes(png[8..12].try_into().unwrap())!=13{return Err(bad("Pictures can be up to 4 MB."));}
 let w=u32::from_be_bytes(png[16..20].try_into().unwrap());let h=u32::from_be_bytes(png[20..24].try_into().unwrap());
 if w==0||h==0||w>4096||h>4096{return Err(bad("PNG dimensions must be 1–4096 pixels."));}Ok((w,h))
}
impl Image{pub fn new(png:Vec<u8>,max_width:i32)->io::Result<Self>{let(w,h)=dimensions(&png)?;let scale=(max_width as f64/(w as f64*15.0)).min(5760.0/(h as f64*15.0)).min(1.0);Ok(Self{png,width:(w as f64*15.0*scale).round().max(15.0) as i32,height:(h as f64*15.0*scale).round().max(15.0) as i32,object:None})}}
pub fn rtf_picture(img:&Image)->String{let(w,h)=dimensions(&img.png).unwrap_or((1,1));let mut s=format!("{{\\pict\\pngblip\\picw{w}\\pich{h}\\picwgoal{}\\pichgoal{} ",img.width,img.height);for b in &img.png{let _=write!(s,"{b:02x}");}s.push('}');s}
pub fn rtf_images(bytes:&[u8])->io::Result<Vec<Image>>{
 let s=String::from_utf8_lossy(bytes);let mut rest=s.as_ref();let mut out=vec![];let mut total=0;
 while let Some(i)=rest.find("{\\pict"){
  rest=&rest[i+6..];let mut depth=1;let mut escaped=false;let mut end=None;
  for (j,ch) in rest.char_indices(){if escaped{escaped=false;continue;}if ch=='\\'{escaped=true;continue;}if ch=='{'{depth+=1;}if ch=='}'{depth-=1;if depth==0{end=Some(j);break;}}}
  let end=end.ok_or_else(||bad("Incomplete image RTF group."))?;let group=&rest[..end];rest=&rest[end+1..];
  if !group.contains("\\pngblip"){return Err(bad("Only embedded PNG pictures can be saved."));}
  let prop=|key:&str|->Option<i32>{let at=group.rfind(key)?+key.len();let n=group[at..].chars().take_while(|c|c.is_ascii_digit()).collect::<String>();n.parse().ok()};
  let width=prop("\\picwgoal").filter(|v|(1..=31680).contains(v)).ok_or_else(||bad("Invalid image width"))?;
  let height=prop("\\pichgoal").filter(|v|(1..=31680).contains(v)).ok_or_else(||bad("Invalid image height"))?;
  let marker=group.to_ascii_lowercase().find("89504e470d0a1a0a").ok_or_else(||bad("PNG bytes not found"))?;
  let hex:Vec<u8>=group.as_bytes()[marker..].iter().copied().filter(|b|!b.is_ascii_whitespace()).collect();
  if hex.len()%2!=0||hex.len()>MAX_PNG*2||!hex.iter().all(u8::is_ascii_hexdigit){return Err(bad("Invalid PNG hexadecimal data"));}
  let png=hex.chunks_exact(2).map(|c|u8::from_str_radix(std::str::from_utf8(c).unwrap(),16).unwrap()).collect::<Vec<_>>();dimensions(&png)?;
  total+=png.len();if total>MAX_TOTAL||out.len()>=MAX_COUNT{return Err(bad("This document has too many or too large pictures (500 pictures, 32 MB)."));}let object=crate::objects::find(&png);out.push(Image{png,width,height,object});
 }Ok(out)
}
pub fn read_media<R:Read+io::Seek>(zip:&mut ZipArchive<R>)->io::Result<HashMap<String,Vec<u8>>>{
 let xml=match zip.by_name("word/_rels/document.xml.rels"){Ok(mut f)=>{if f.size()>1024*1024{return Err(bad("Too many relationships"));}let mut s=String::new();f.by_ref().take(1024*1024+1).read_to_string(&mut s)?;s},Err(zip::result::ZipError::FileNotFound)=>return Ok(HashMap::new()),Err(e)=>return Err(io::Error::other(e))};
 let rels=roxmltree::Document::parse(&xml).map_err(io::Error::other)?;let mut out=HashMap::new();let mut total=0;
 let take=|zip:&mut ZipArchive<R>,name:&str,max:u64|->Option<Vec<u8>>{let mut f=zip.by_name(name).ok()?;if f.size()>max{return None;}let mut v=vec![];f.by_ref().take(max+1).read_to_end(&mut v).ok()?;(v.len() as u64<=max).then_some(v)};
 // Pictures and charts that cannot be shown stay out of the map; the drawing then appears as a label.
 for n in rels.descendants().filter(|n|n.is_element()&&n.tag_name().name()=="Relationship"&&n.attribute("TargetMode")!=Some("External")){
  let kind=n.attribute("Type").and_then(|t|t.strip_prefix(REL)).unwrap_or("");if !matches!(kind,"/image"|"/chart"|"/theme"|"/diagramData"){continue;}
  let (Some(id),Some(target))=(n.attribute("Id"),n.attribute("Target")) else{continue;};let name=target.strip_prefix('/').map_or_else(||format!("word/{target}"),str::to_owned);if name.contains("..")||name.contains(['\\',':']){continue;}
  if kind=="/theme"{if let Some(t)=take(zip,&name,4*1024*1024).and_then(|v|crate::object_xml::theme(&String::from_utf8_lossy(&v))){out.insert("theme".into(),t);}continue;}
  // SmartArt brings along how it looked when it was saved; it is found by the number in its name.
  if kind=="/diagramData"{let digits=|s:&str|s.rsplit('/').next().unwrap_or("").chars().filter(char::is_ascii_digit).collect::<String>();let all:Vec<&str>=rels.descendants().filter(|n|n.attribute("Type").is_some_and(|t|t.ends_with("/diagramDrawing"))).filter_map(|n|n.attribute("Target")).collect();
   if let Some(t)=all.iter().find(|t|digits(t)==digits(&name)).or(all.first().filter(|_|all.len()==1)){let part=t.strip_prefix('/').map_or_else(||format!("word/{t}"),str::to_owned);if !part.contains("..")&&let Some(v)=take(zip,&part,8*1024*1024){out.insert(id.into(),v);}}continue;}
  if out.len()>=MAX_COUNT{continue;}let Some(data)=take(zip,&name,if kind=="/chart"{8*1024*1024}else{40*1024*1024}) else{continue;};
  let data=if kind=="/chart"{data}else{match crate::objects::to_png(&data){Ok(v)=>v,Err(_)=>continue}};if total+data.len()>MAX_TOTAL{continue;}total+=data.len();out.insert(id.into(),data);
 }Ok(out)
}
pub fn from_drawing(node:roxmltree::Node,images:Option<&HashMap<String,Vec<u8>>>)->io::Result<Image>{crate::object_xml::read(node,images)}
pub fn drawing_xml(img:&Image,i:usize)->String{
 if let Some(x)=crate::object_xml::write(img,i,&format!("rIdImage{i}"),&format!("rIdChart{i}"),&crate::object_xml::inside(img).iter().enumerate().map(|(k,p)|format!("rId{}{i}p{k}",if crate::object_xml::needs_media(p){"Image"}else{"Chart"})).collect::<Vec<_>>(),None){return x;}
 let w=img.width as i64*635;let h=img.height as i64*635;
 format!(r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{w}" cy="{h}"/><wp:docPr id="{i}" name="Picture {i}"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{i}" name="Image {i}.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rIdImage{i}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#)
}
/// Every picture and chart that needs a file, with the number in its name.
pub fn files(images:&[Image])->Vec<(String,std::borrow::Cow<'_,Image>)>{use std::borrow::Cow;images.iter().enumerate().filter(|(_,i)|!i.object.as_deref().is_some_and(|o|o.equation().is_some())).flat_map(|(i,img)|std::iter::once(((i+1).to_string(),Cow::Borrowed(img))).chain(crate::object_xml::inside(img).into_iter().enumerate().map(move |(k,p)|(format!("{}p{k}",i+1),Cow::Owned(p))))).collect()}
pub fn add_relationships(base:&str,images:&[(String,std::borrow::Cow<Image>)])->String{let mut text=base.trim_end_matches("</Relationships>").to_owned();for (i,img) in images{let _=if crate::object_xml::needs_media(img){write!(text,r#"<Relationship Id="rIdImage{i}" Type="{REL}/image" Target="media/image{i}.png"/>"#)}else{write!(text,r#"<Relationship Id="rIdChart{i}" Type="{REL}/chart" Target="charts/chart{i}.xml"/>"#)};}text.push_str("</Relationships>");text}
pub fn html_image(img:&Image)->String{
 let alphabet=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";let mut b64=String::new();let shown=crate::object_xml::media(img).unwrap_or_else(|_|img.png.clone());let edited=matches!(img.object.as_deref().map(|o|&o.kind),Some(crate::objects::Kind::Picture(_)));let shown=if edited{img.png.clone()}else{shown};let width=img.object.as_deref().filter(|o|o.floats()).map_or(img.width,|o|o.w);for c in shown.chunks(3){let n=(c[0] as u32)<<16|(c.get(1).copied().unwrap_or(0) as u32)<<8|c.get(2).copied().unwrap_or(0) as u32;for (j,shift) in [18,12,6,0].into_iter().enumerate(){b64.push(if j>=c.len()+1{'='}else{alphabet[((n>>shift)&63) as usize] as char});}}
 format!("<img alt=\"Embedded picture\" style=\"max-width:100%;width:{}pt;height:auto\" src=\"data:image/png;base64,{b64}\">",width as f32/20.0)
}

#[cfg(test)]pub fn sample()->Vec<u8>{crate::objects::Pixels{w:60,h:40,data:[200,90,30,255].repeat(2400)}.png(true).unwrap()}
#[cfg(test)]mod tests{use super::*;
#[test]fn reject_invalid_and_oversized_png(){assert!(dimensions(b"not a PNG").is_err());let mut b=vec![0;33];b[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");b[8..12].copy_from_slice(&13u32.to_be_bytes());b[12..16].copy_from_slice(b"IHDR");b[16..20].copy_from_slice(&5000u32.to_be_bytes());b[20..24].copy_from_slice(&1u32.to_be_bytes());assert!(dimensions(&b).is_err());assert!(rtf_images(br"{\pict\jpegblip 0000}").is_err());}
}

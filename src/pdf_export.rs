use std::{collections::{BTreeMap,BTreeSet},io::{self,Write}};
use flate2::{Compression,write::ZlibEncoder};
use crate::pdf_text::{Face,be16,rtl};

pub struct PageImage{pub width:u32,pub height:u32,pub bgra:Vec<u8>}
pub struct Glyph{pub id:u16,pub x:f64}
/// One line fragment in a single font. Coordinates are page-image pixels.
pub struct Span{pub face:usize,pub size:f64,pub y:f64,pub glyphs:Vec<Glyph>,pub color:[u8;3],pub bold:bool,pub slant:bool,pub text:String,
    /// One character per glyph, so a character map alone is enough to read it.
    pub simple:bool}
#[derive(Default)]struct Used{id:usize,glyphs:BTreeSet<u16>,map:BTreeMap<u16,String>}
pub struct Pdf{data:Vec<u8>,offsets:Vec<usize>,count:usize,width_twips:i32,height_twips:i32,written:usize,fonts:BTreeMap<usize,Used>,bookmarks:Vec<(u8,String,usize)>}
fn deflate(b:&[u8])->io::Result<Vec<u8>>{let mut e=ZlibEncoder::new(Vec::new(),Compression::fast());e.write_all(b)?;e.finish()}
fn hex(s:&str)->String{s.encode_utf16().map(|u|format!("{u:04X}")).collect()}
impl Pdf{
    pub fn new(count:usize,width_twips:i32,height_twips:i32)->io::Result<Self>{
        if count==0||count>1000||width_twips<=0||height_twips<=0{return Err(io::Error::other("PDF export supports 1–1000 pages"));}
        let mut p=Self{data:b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec(),offsets:vec![0;3+count*3],count,width_twips,height_twips,written:0,fonts:BTreeMap::new(),bookmarks:vec![]};
        let kids=(0..count).map(|i|format!("{} 0 R",3+i*3)).collect::<Vec<_>>().join(" ");
        p.object(2,format!("<< /Type /Pages /Count {count} /Kids [{kids}] >>").as_bytes())?;
        Ok(p)
    }
    /// Size of the pages that follow.
    pub fn paper(&mut self,w:i32,h:i32){if w>0&&h>0{self.width_twips=w;self.height_twips=h;}}
    fn object(&mut self,id:usize,body:&[u8])->io::Result<()>{
        if self.data.len()+body.len()>100*1024*1024{return Err(io::Error::other("PDF exceeds 100 MiB export limit"));}
        self.offsets[id]=self.data.len();write!(self.data,"{id} 0 obj\n")?;self.data.extend_from_slice(body);self.data.extend_from_slice(b"\nendobj\n");Ok(())
    }
    fn stream(&mut self,id:usize,dict:&str,raw:&[u8])->io::Result<()>{
        let z=deflate(raw)?;let mut body=format!("<< {dict} /Filter /FlateDecode /Length {} >>\nstream\n",z.len()).into_bytes();body.extend_from_slice(&z);body.extend_from_slice(b"\nendstream");self.object(id,&body)
    }
    #[cfg(test)]pub fn page(&mut self,image:&PageImage)->io::Result<()>{self.text_page(image,&[],&[])}
    /// Text over its background. A plain white background is left out.
    pub fn text_page(&mut self,image:&PageImage,spans:&[Span],faces:&[Face])->io::Result<()>{
        if self.written>=self.count||image.width==0||image.height==0||image.bgra.len()!=image.width as usize*image.height as usize*4{return Err(io::Error::other("Invalid page pixels"));}
        let (w,h)=(self.width_twips as f64/20.0,self.height_twips as f64/20.0);let id=3+self.written*3;
        let blank=!spans.is_empty()&&image.bgra.chunks_exact(4).all(|p|p[..3]==[255;3]);
        let mut content=if blank{String::new()}else{format!("q\n{w:.2} 0 0 {h:.2} 0 0 cm\n/Im0 Do\nQ\n")};
        let (kx,ky)=(w/image.width as f64,h/image.height as f64);let mut names=BTreeSet::new();
        for s in spans.iter().filter(|s|!s.glyphs.is_empty()&&s.size>0.0){
            let face=&faces[s.face];let next=self.offsets.len();
            let used=self.fonts.entry(s.face).or_insert_with(||Used{id:next,..Used::default()});if used.id==next{self.offsets.resize(next+5,0);}
            names.insert(s.face);used.glyphs.extend(s.glyphs.iter().map(|g|g.id));
            // Right-to-left glyphs are stored left to right; readers restore the order themselves.
            let rtl=s.text.chars().any(rtl);let mut chars:Vec<char>=s.text.chars().collect();if rtl&&chars.len()!=s.glyphs.len(){chars=s.text.trim().chars().collect();}if rtl&&!s.simple{chars.reverse();}
            let paired=chars.len()==s.glyphs.len();if paired{for (g,c) in s.glyphs.iter().zip(&chars){used.map.entry(g.id).or_insert(c.to_string());}}
            let size=s.size*ky;let actual=!s.simple&&!s.text.is_empty()&&!(rtl&&paired);if actual{content.push_str(&format!("/Span << /ActualText <FEFF{}> >> BDC\n",hex(&s.text)));}
            let [r,g,b]=s.color.map(|c|c as f64/255.0);content.push_str(&format!("BT {r:.3} {g:.3} {b:.3} rg /F{} {size:.3} Tf ",s.face));
            if s.bold{content.push_str(&format!("2 Tr {:.3} w {r:.3} {g:.3} {b:.3} RG ",size*0.03));}
            content.push_str(&format!("1 0 {} 1 {:.3} {:.3} Tm [",if s.slant{"0.2126"}else{"0"},s.glyphs[0].x*kx,h-s.y*ky));
            for (i,g) in s.glyphs.iter().enumerate(){
                content.push_str(&format!("<{:04X}>",g.id));
                // Correct the font's own advance to the position on the page.
                if let Some(n)=s.glyphs.get(i+1){let own=face.widths.get(g.id as usize).copied().unwrap_or(0) as f64/face.units as f64;let fix=(own-(n.x-g.x)*kx/size)*1000.0;if fix.abs()>=0.5{content.push_str(&format!("{fix:.0}"));}}
            }
            content.push_str("] TJ");if s.bold{content.push_str(" 0 Tr");}content.push_str(" ET\n");if actual{content.push_str("EMC\n");}
        }
        let fonts:String=names.iter().map(|f|format!("/F{f} {} 0 R ",self.fonts[f].id)).collect();
        let page=format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] /Resources << {}/Font << {fonts}>> >> /Contents {} 0 R >>",if blank{String::new()}else{format!("/XObject << /Im0 {} 0 R >> ",id+1)},id+2);
        self.object(id,page.as_bytes())?;
        if blank{self.object(id+1,b"null")?;}else{
            let mut rgb=Vec::with_capacity(image.bgra.len()/4*3);for p in image.bgra.chunks_exact(4){rgb.extend_from_slice(&[p[2],p[1],p[0]]);}
            self.stream(id+1,&format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8",image.width,image.height),&rgb)?;
        }
        self.stream(id+2,"",content.as_bytes())?;self.written+=1;Ok(())
    }
    /// Bookmarks: heading level, title and zero-based page.
    pub fn outline(&mut self,entries:&[(u8,String,usize)]){self.bookmarks=entries.to_vec();}
    fn write_outline(&mut self)->io::Result<()>{
        let e=std::mem::take(&mut self.bookmarks);if e.is_empty(){return self.object(1,b"<< /Type /Catalog /Pages 2 0 R >>");}
        let root=self.offsets.len();self.offsets.resize(root+1+e.len(),0);let h=self.height_twips as f64/20.0;
        let parent:Vec<Option<usize>>=(0..e.len()).map(|i|(0..i).rev().find(|k|e[*k].0<e[i].0)).collect();let kids=|p:Option<usize>|(0..e.len()).filter(|i|parent[*i]==p).collect::<Vec<_>>();let id=|i:usize|root+1+i;
        let top=kids(None);self.object(root,format!("<< /Type /Outlines /First {} 0 R /Last {} 0 R /Count {} >>",id(top[0]),id(top[top.len()-1]),e.len()).as_bytes())?;
        fn below(kids:&dyn Fn(Option<usize>)->Vec<usize>,i:usize)->usize{kids(Some(i)).into_iter().map(|k|1+below(kids,k)).sum()}
        for i in 0..e.len(){
            let family=kids(parent[i]);let at=family.iter().position(|k|*k==i).unwrap();let own=kids(Some(i));let mut s=format!("<< /Title <FEFF{}> /Parent {} 0 R /Dest [{} 0 R /XYZ 0 {h:.0} 0]",hex(&e[i].1),parent[i].map_or(root,&id),3+e[i].2.min(self.count-1)*3);
            if at>0{s.push_str(&format!(" /Prev {} 0 R",id(family[at-1])));}if let Some(n)=family.get(at+1){s.push_str(&format!(" /Next {} 0 R",id(*n)));}
            if let (Some(a),Some(b))=(own.first(),own.last()){s.push_str(&format!(" /First {} 0 R /Last {} 0 R /Count {}",id(*a),id(*b),below(&kids,i)));}s.push_str(" >>");self.object(id(i),s.as_bytes())?;
        }
        self.object(1,format!("<< /Type /Catalog /Pages 2 0 R /Outlines {root} 0 R /PageMode /UseOutlines >>").as_bytes())
    }
    #[cfg(test)]pub fn finish(self)->io::Result<Vec<u8>>{self.finish_with(&[])}
    pub fn finish_with(mut self,faces:&[Face])->io::Result<Vec<u8>>{
        if self.written!=self.count{return Err(io::Error::other("Incomplete PDF export"));}
        for (n,used) in std::mem::take(&mut self.fonts){
            let f=&faces[n];let id=used.id;let k=|v:i16|(v as i32*1000/f.units as i32).to_string();
            let name=format!("{}+{}{}{}",(0..6).map(|i|(b'A'+((n/26usize.pow(i))%26) as u8) as char).collect::<String>(),f.name,if f.weight>=600{"Bold"}else{""},if f.slanted{"Italic"}else{""});
            self.object(id,format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>",id+1,id+4).as_bytes())?;
            let widths:String=used.glyphs.iter().map(|g|format!("{g} [{}] ",f.widths.get(*g as usize).copied().unwrap_or(0) as u32*1000/f.units as u32)).collect();
            self.object(id+1,format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /CIDToGIDMap /Identity /W [{widths}] >>",id+2).as_bytes())?;
            self.object(id+2,format!("<< /Type /FontDescriptor /FontName /{name} /Flags {} /FontBBox [{}] /ItalicAngle {} /Ascent {} /Descent {} /CapHeight {} /StemV {} /FontFile2 {} 0 R >>",if f.slanted{68}else{4},f.bounds.map(k).join(" "),if f.slanted{-12}else{0},k(f.ascent),k(f.descent),k(f.ascent),if f.weight>=600{140}else{80},id+3).as_bytes())?;
            let font=subset(f,&used.glyphs)?;self.stream(id+3,&format!("/Length1 {}",font.len()),&font)?;
            let mut map=String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /Adobe-Identity-UCS def /CMapType 2 def\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
            for part in used.map.iter().collect::<Vec<_>>().chunks(100){map.push_str(&format!("{} beginbfchar\n",part.len()));for (g,s) in part{map.push_str(&format!("<{g:04X}> <{}>\n",hex(s)));}map.push_str("endbfchar\n");}
            map.push_str("endcmap CMapName currentdict /CMap defineresource pop end end\n");self.stream(id+4,"",map.as_bytes())?;
        }
        self.write_outline()?;
        let xref=self.data.len();write!(self.data,"xref\n0 {}\n0000000000 65535 f \n",self.offsets.len())?;
        for offset in self.offsets.iter().skip(1){writeln!(self.data,"{offset:010} 00000 n ")?;}
        write!(self.data,"trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",self.offsets.len())?;Ok(self.data)
    }
}
/// A font file with the same glyph numbers but only the outlines in use.
pub fn subset(f:&Face,used:&BTreeSet<u16>)->io::Result<Vec<u8>>{
    let get=|t:&[u8;4]|f.tables.iter().find(|x|x.0==*t).map(|x|x.1.as_slice()).unwrap_or(&[]);let (head,loca,glyf)=(get(b"head"),get(b"loca"),get(b"glyf"));let long=be16(head,50)!=0;let count=f.widths.len();
    let at=|g:usize|if long{(be16(loca,g*4) as usize)<<16|be16(loca,g*4+2) as usize}else{be16(loca,g*2) as usize*2};
    let outline=|g:usize|glyf.get(at(g)..at(g+1).max(at(g))).unwrap_or(&[]);
    let mut keep:BTreeSet<u16>=used.clone();keep.insert(0);let mut todo:Vec<u16>=keep.iter().copied().collect();
    while let Some(g)=todo.pop(){
        let o=outline(g as usize);if o.len()<10||(be16(o,0) as i16)>=0{continue;}let mut p=10;
        loop{let flags=be16(o,p);let part=be16(o,p+2);if keep.insert(part){todo.push(part);}p+=4+if flags&1!=0{4}else{2}+if flags&8!=0{2}else if flags&0x40!=0{4}else if flags&0x80!=0{8}else{0};if flags&0x20==0||p>=o.len(){break;}}
    }
    let (mut new_loca,mut new_glyf)=(Vec::with_capacity(count*4+4),Vec::new());
    for g in 0..count{new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());if keep.contains(&(g as u16)){new_glyf.extend_from_slice(outline(g));while new_glyf.len()%4!=0{new_glyf.push(0);}}}
    new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());if new_glyf.is_empty(){new_glyf.extend_from_slice(&[0;4]);}
    let mut new_head=head.to_vec();if new_head.len()<54{return Err(io::Error::other("Unreadable font"));}new_head[8..12].fill(0);new_head[50..52].copy_from_slice(&1u16.to_be_bytes());
    let mut tables:Vec<([u8;4],Vec<u8>)>=f.tables.iter().map(|(t,v)|(*t,match t{b"head"=>new_head.clone(),b"loca"=>new_loca.clone(),b"glyf"=>new_glyf.clone(),_=>v.clone()})).collect();tables.sort_by_key(|t|t.0);
    let n=tables.len() as u16;let power=15-n.leading_zeros() as u16;let range=16u16<<power;
    let mut out=vec![0,1,0,0];for v in [n,range,power,n*16-range]{out.extend_from_slice(&v.to_be_bytes());}let mut offset=12+16*tables.len();
    for (t,v) in &tables{
        let sum=v.chunks(4).fold(0u32,|a,c|{let mut b=[0;4];b[..c.len()].copy_from_slice(c);a.wrapping_add(u32::from_be_bytes(b))});
        out.extend_from_slice(t);for v in [sum,offset as u32,v.len() as u32]{out.extend_from_slice(&v.to_be_bytes());}offset+=v.len().div_ceil(4)*4;
    }
    for (_,v) in &tables{out.extend_from_slice(v);while out.len()%4!=0{out.push(0);}}Ok(out)
}
#[cfg(test)]mod tests{use super::*;#[test]fn valid_xref_and_two_pages(){
 let mut p=Pdf::new(2,11906,16838).unwrap();let image=PageImage{width:2,height:2,bgra:vec![255;16]};p.page(&image).unwrap();p.page(&image).unwrap();let data=p.finish().unwrap();
 let text=String::from_utf8_lossy(&data);assert!(text.contains("/Count 2"));assert!(text.contains("/MediaBox [0 0 595.30 841.90]"));assert!(text.ends_with("%%EOF\n"));
 let xref=text.rsplit_once("startxref\n").unwrap().1.lines().next().unwrap().parse::<usize>().unwrap();assert_eq!(&data[xref..xref+4],b"xref");
 let tail=std::str::from_utf8(&data[xref..]).unwrap();for (i,line) in tail.lines().skip(3).take(8).enumerate(){let offset=line[..10].parse::<usize>().unwrap();assert!(data[offset..].starts_with(format!("{} 0 obj",i+1).as_bytes()));}
}}


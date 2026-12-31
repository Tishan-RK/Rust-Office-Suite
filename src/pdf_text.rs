//! Page output as positioned text. A page is recorded once as an enhanced
//! metafile; its text records become PDF text with embedded fonts, and everything
//! else (pictures, borders, shading, watermark) is painted behind it.
use crate::pdf_export::{Glyph,PageImage,Span};
use std::{collections::HashMap,ffi::c_void,io,ptr::{null,null_mut}};
use windows_sys::Win32::{Foundation::{LPARAM,POINT,RECT},Graphics::Gdi::*};

const TEXT_RECORD:u32=84;const GLYPHS:u32=0x10;const OPAQUE_BOX:u32=2;const PAIRS:u32=0x2000;
pub struct Recording(HENHMETAFILE);
impl Drop for Recording{fn drop(&mut self){unsafe{DeleteEnhMetaFile(self.0);}}}
impl Recording{
    /// `draw` paints one page of the given size, in twips, at screen resolution.
    pub unsafe fn new(screen:HDC,width:i32,height:i32,draw:impl FnOnce(HDC)->io::Result<()>)->io::Result<Self>{unsafe{
        // The frame is in hundredths of a millimetre of the reference device.
        let px=|t:i32,cap:u32|t as f64*GetDeviceCaps(screen,cap as i32) as f64/1440.0;
        let mm=|v:f64,size:u32,res:u32|(v*GetDeviceCaps(screen,size as i32) as f64*100.0/GetDeviceCaps(screen,res as i32).max(1) as f64).round() as i32;
        let frame=RECT{left:0,top:0,right:mm(px(width,LOGPIXELSX),HORZSIZE,HORZRES),bottom:mm(px(height,LOGPIXELSY),VERTSIZE,VERTRES)};
        let dc=CreateEnhMetaFileW(screen,null(),&frame,null());if dc.is_null(){return Err(io::Error::other("Cannot record page"));}
        let result=draw(dc);let file=CloseEnhMetaFile(dc);if file.is_null(){return Err(io::Error::other("Cannot record page"));}
        let r=Self(file);result?;Ok(r)
    }}
    unsafe fn surface<T>(&self,screen:HDC,w:i32,h:i32,paint:impl FnOnce(HDC,&RECT)->T)->io::Result<(PageImage,T)>{unsafe{
        if w<=0||h<=0||w as i64*h as i64>24_000_000{return Err(io::Error::other("Page exceeds raster export limit"));}
        let mut bi:BITMAPINFO=std::mem::zeroed();bi.bmiHeader=BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:w,biHeight:-h,biPlanes:1,biBitCount:32,biCompression:BI_RGB,..std::mem::zeroed()};
        let dc=CreateCompatibleDC(screen);if dc.is_null(){return Err(io::Error::other("Cannot create page rendering context"));}
        let mut bits:*mut c_void=null_mut();let bmp=CreateDIBSection(dc,&bi,DIB_RGB_COLORS,&mut bits,null_mut(),0);if bmp.is_null()||bits.is_null(){DeleteDC(dc);return Err(io::Error::other("Cannot allocate page bitmap"));}
        let old=SelectObject(dc,bmp);PatBlt(dc,0,0,w,h,WHITENESS);SetStretchBltMode(dc,HALFTONE);let r=RECT{left:0,top:0,right:w,bottom:h};
        let v=paint(dc,&r);GdiFlush();let bgra=std::slice::from_raw_parts(bits as *const u8,(w*h*4) as usize).to_vec();SelectObject(dc,old);DeleteObject(bmp);DeleteDC(dc);
        Ok((PageImage{width:w as u32,height:h as u32,bgra},v))
    }}
    /// The whole page as pixels.
    pub unsafe fn image(&self,screen:HDC,w:i32,h:i32)->io::Result<PageImage>{unsafe{let (i,ok)=self.surface(screen,w,h,|dc,r|PlayEnhMetaFile(dc,self.0,r))?;if ok==0{return Err(io::Error::other("Cannot paint page"));}Ok(i)}}
    /// Background pixels and text. `text` is the page's text in reading order.
    pub unsafe fn split(&self,screen:HDC,w:i32,h:i32,text:&str,fonts:&mut Fonts)->io::Result<(PageImage,Vec<Span>)>{unsafe{
        let mut p=Player{fonts,spans:vec![],known:vec![],reverse:HashMap::new(),text};
        let (image,ok)=self.surface(screen,w,h,|dc,r|EnumEnhMetaFile(dc,self.0,Some(record),&mut p as *mut _ as *const c_void,r))?;
        if ok==0{return Err(io::Error::other("Cannot read page text"));}
        let Player{mut spans,known,..}=p;assign(&mut spans,&known,text);Ok((image,spans))
    }}
}
/// Fonts used so far, identified by their header table.
#[derive(Default)]pub struct Fonts{pub list:Vec<Face>,index:HashMap<Vec<u8>,Option<usize>>}
pub struct Face{pub name:String,pub units:u16,pub ascent:i16,pub descent:i16,pub bounds:[i16;4],pub weight:u16,pub slanted:bool,pub widths:Vec<u16>,pub tables:Vec<([u8;4],Vec<u8>)>}
fn tag(t:&[u8;4])->u32{u32::from_le_bytes(*t)}
unsafe fn table(dc:HDC,t:&[u8;4])->Option<Vec<u8>>{unsafe{
    let n=GetFontData(dc,tag(t),0,null_mut(),0);if n==u32::MAX||n==0||n>40*1024*1024{return None;}
    let mut v=vec![0u8;n as usize];(GetFontData(dc,tag(t),0,v.as_mut_ptr() as *mut c_void,n)==n).then_some(v)
}}
pub fn be16(b:&[u8],at:usize)->u16{b.get(at..at+2).map_or(0,|v|u16::from_be_bytes([v[0],v[1]]))}
impl Fonts{
    unsafe fn find(&mut self,dc:HDC)->Option<usize>{unsafe{
        let mut key=table(dc,b"head")?;key.extend(table(dc,b"hhea")?);if let Some(v)=self.index.get(&key){return *v;}
        let face=load(dc);let v=face.map(|f|{self.list.push(f);self.list.len()-1});self.index.insert(key,v);v
    }}
}
pub unsafe fn load(dc:HDC)->Option<Face>{unsafe{
    let os2=table(dc,b"OS/2")?;
    // Respect fonts whose licence forbids embedding.
    if be16(&os2,8)&0xf==2{return None;}
    let mut tables=vec![];for t in [b"head",b"hhea",b"hmtx",b"maxp",b"loca",b"glyf"]{tables.push((*t,table(dc,t)?));}
    for t in [b"cvt ",b"fpgm",b"prep"]{if let Some(v)=table(dc,t){tables.push((*t,v));}}
    let (head,hhea,hmtx,maxp)=(&tables[0].1,&tables[1].1,&tables[2].1,&tables[3].1);
    let units=be16(head,18).max(16);let count=be16(maxp,4) as usize;let metrics=(be16(hhea,34) as usize).max(1);
    let widths=(0..count).map(|g|be16(hmtx,g.min(metrics-1)*4)).collect();
    let mut face=[0u16;64];let n=GetTextFaceW(dc,64,face.as_mut_ptr()).max(1) as usize;
    let name:String=String::from_utf16_lossy(&face[..n-1]).chars().filter(|c|c.is_ascii_alphanumeric()).collect();
    Some(Face{name:if name.is_empty(){"Font".into()}else{name},units,ascent:be16(hhea,4) as i16,descent:be16(hhea,6) as i16,bounds:std::array::from_fn(|i|be16(head,36+i*2) as i16),weight:be16(&os2,4),slanted:be16(&os2,62)&1!=0||be16(head,44)&2!=0,widths,tables})
}}
struct Player<'a>{fonts:&'a mut Fonts,spans:Vec<Span>,
    /// Whether the recorded characters, rather than shaped glyphs, were available.
    known:Vec<(bool,Option<bool>)>,reverse:HashMap<usize,HashMap<u16,char>>,text:&'a str}
fn word(b:&[u8],at:usize)->u32{b.get(at..at+4).map_or(0,|v|u32::from_le_bytes([v[0],v[1],v[2],v[3]]))}
unsafe extern "system" fn record(dc:HDC,table:*const HANDLETABLE,rec:*const ENHMETARECORD,handles:i32,data:LPARAM)->i32{unsafe{
    let p=&mut *(data as *mut Player);
    if (*rec).iType==TEXT_RECORD{let b=std::slice::from_raw_parts(rec as *const u8,(*rec).nSize as usize);if text(dc,b,p).is_some(){return 1;}}
    PlayEnhMetaFileRecord(dc,table,rec,handles as u32);1
}}
/// Convert one text record. None leaves it to be painted with the background.
unsafe fn text(dc:HDC,b:&[u8],p:&mut Player)->Option<()>{unsafe{
    let n=word(b,44) as usize;let options=word(b,52);let at=word(b,48) as usize;if n==0&&options&OPAQUE_BOX==0{return Some(());}
    let mut point=POINT{x:word(b,36) as i32,y:word(b,40) as i32};let units:Vec<u16>=(0..n).map(|i|b.get(at+i*2..at+i*2+2).map(|v|u16::from_le_bytes([v[0],v[1]]))).collect::<Option<_>>()?;
    let align=GetTextAlign(dc);let mut lf:LOGFONTW=std::mem::zeroed();GetObjectW(GetCurrentObject(dc,OBJ_FONT as u32),std::mem::size_of::<LOGFONTW>() as i32,&mut lf as *mut _ as *mut c_void);
    if align&TA_UPDATECP!=0||lf.lfEscapement!=0||lf.lfOrientation!=0{return None;}
    let step=if options&PAIRS!=0{8}else{4};let dx:Vec<i32>=(0..n).map(|i|word(b,word(b,72) as usize+i*step) as i32).collect();
    let mut tm:TEXTMETRICW=std::mem::zeroed();GetTextMetricsW(dc,&mut tm);let total:i32=dx.iter().sum();
    match align&6{2=>point.x-=total,6=>point.x-=total/2,_=>{}}
    let base=match align&24{24=>point.y,8=>point.y-tm.tmDescent,_=>point.y+tm.tmAscent};
    let color=GetTextColor(dc);let blank=options&GLYPHS==0&&units.iter().all(|u|matches!(*u,0x20|0xa0|0x09|0x0d|0x0a));
    let (face,glyphs)=if n==0||blank{(None,vec![])}else{
        let face=p.fonts.find(dc)?;let mut g=vec![0u16;n];
        if options&GLYPHS!=0{g.copy_from_slice(&units);}else if units.iter().any(|u|(0xd800..0xe000).contains(u))||GetGlyphIndicesW(dc,units.as_ptr(),n as i32,g.as_mut_ptr(),1)==u32::MAX||g.contains(&0xffff){return None;}
        (Some(face),g)};
    // Shading behind the text belongs to the background.
    let fill=|r:RECT|{let brush=CreateSolidBrush(GetBkColor(dc));FillRect(dc,&r,brush);DeleteObject(brush);};
    if options&OPAQUE_BOX!=0{fill(RECT{left:word(b,56) as i32,top:word(b,60) as i32,right:word(b,64) as i32,bottom:word(b,68) as i32});}
    if GetBkMode(dc)==OPAQUE as i32&&n>0{fill(RECT{left:point.x,top:base-tm.tmAscent,right:point.x+total,bottom:base+tm.tmDescent});}
    let mark=|top:i32,thick:i32|{let t=thick.max(1);let brush=CreateSolidBrush(color);FillRect(dc,&RECT{left:point.x,top,right:point.x+total,bottom:top+t},brush);DeleteObject(brush);};
    let em=if lf.lfHeight<0{-lf.lfHeight}else{tm.tmHeight-tm.tmInternalLeading};
    if lf.lfUnderline!=0{mark(base+(em/10).max(1),em/16);}if lf.lfStrikeOut!=0{mark(base-em*3/10,em/16);}
    let Some(face)=face else{return Some(())};
    // Logical units to page pixels, at sub-pixel precision.
    let mut probe=[POINT{x:0,y:0},POINT{x:10000,y:0},POINT{x:0,y:10000}];LPtoDP(dc,probe.as_mut_ptr(),3);
    let (sx,sy)=((probe[1].x-probe[0].x) as f64/10000.0,(probe[2].y-probe[0].y) as f64/10000.0);
    let place=|x:f64,y:f64|(probe[0].x as f64+x*sx,probe[0].y as f64+y*sy);
    let mut x=point.x as f64;let mut out=vec![];for (g,d) in glyphs.iter().zip(&dx){out.push(Glyph{id:*g,x:place(x,0.0).0});x+=*d as f64;}
    let f=&p.fonts.list[face];let bold=lf.lfWeight>=600&&f.weight<600;let slant=lf.lfItalic!=0&&!f.slanted;
    // Direction, when at least one unshaped letter reveals it.
    let mut known=options&GLYPHS==0;let mut direction=None;let mut text=String::from_utf16_lossy(&units);
    if !known{
        let source=p.text;let map=p.reverse.entry(face).or_insert_with(||{let mut m=HashMap::new();let mut all:Vec<char>=source.chars().filter(|c|(*c as u32)<0x10000).collect();all.sort();all.dedup();
            for c in all{let u=[c as u16];let mut g=[0xffffu16];if GetGlyphIndicesW(dc,u.as_ptr(),1,g.as_mut_ptr(),1)!=u32::MAX&&g[0]!=0xffff{m.entry(g[0]).or_insert(c);}}m});
        direction=glyphs.iter().filter_map(|g|map.get(g)).find(|c|c.is_alphabetic()).map(|c|rtl(*c));
        let found:Option<String>=glyphs.iter().map(|g|map.get(g)).collect();
        if let Some(t)=found&&t.chars().all(|c|(c as u32)<0x590){text=t;known=true;}else{text=String::new();}
    }
    p.known.push((known,direction));p.spans.push(Span{face,size:em as f64*sy.abs(),y:place(0.0,base as f64).1,glyphs:out,color:[color as u8,(color>>8) as u8,(color>>16) as u8],bold,slant,text,simple:options&GLYPHS==0});
    Some(())
}}
/// Whether a character belongs to a right-to-left script.
pub fn rtl(c:char)->bool{matches!(c as u32,0x590..=0x8ff|0xfb1d..=0xfdff|0xfe70..=0xfeff)}
/// Give shaped spans the text that lies between their recognised neighbours.
fn assign(spans:&mut [Span],known:&[(bool,Option<bool>)],text:&str){
    let all:Vec<char>=text.chars().filter(|c|!c.is_control()&&*c!='\u{fffc}').collect();let mut at=0;let mut waiting:Vec<usize>=vec![];
    let share=|spans:&mut [Span],ids:&[usize],chars:&[char]|{
        let total:usize=ids.iter().map(|i|spans[*i].glyphs.len()).sum::<usize>().max(1);let (mut from,mut seen)=(0,0);
        for (k,i) in ids.iter().enumerate(){seen+=spans[*i].glyphs.len();let mut to=if k+1==ids.len(){chars.len()}else{chars.len()*seen/total};
            // Break between words when shares are estimated.
            if k+1<ids.len()&&let Some(d)=(0..12).find(|d|to+d<chars.len()&&chars[to+d]==' '||*d<=to&&to-d>from&&chars[to-d]==' '){to=if to+d<chars.len()&&chars[to+d]==' '{to+d+1}else{to-d+1};}
            let to=to.clamp(from,chars.len());spans[*i].text=chars[from..to].iter().collect();from=to;}
    };
    // Neighbouring scripts are matched by direction before lengths are compared.
    let share=|spans:&mut [Span],ids:&[usize],chars:&[char]|{
        let mut runs:Vec<(bool,std::ops::Range<usize>)>=vec![];for (i,c) in chars.iter().enumerate(){let d=rtl(*c);match runs.last_mut(){Some(r) if r.0==d||!c.is_alphanumeric()=>r.1.end=i+1,_=>runs.push((d,i..i+1))}}
        let mut groups:Vec<(bool,Vec<usize>)>=vec![];for i in ids{let d=known[*i].1.or(groups.last().map(|g|g.0)).unwrap_or(false);match groups.last_mut(){Some(g) if g.0==d=>g.1.push(*i),_=>groups.push((d,vec![*i]))}}
        if groups.len()==runs.len()&&groups.iter().zip(&runs).all(|(g,r)|g.0==r.0){for (g,r) in groups.iter().zip(runs){share(spans,&g.1,&chars[r.1]);}}else{share(spans,ids,chars);}
    };
    for i in 0..spans.len(){
        if !known[i].0{waiting.push(i);continue;}
        let want:Vec<char>=spans[i].text.chars().collect();if want.iter().all(|c|c.is_whitespace()){continue;}
        // A short span must be close; otherwise it could match much later text.
        let reach=if waiting.is_empty(){want.len()+64}else{4000};
        if let Some(found)=(at..all.len().min(at+reach)).find(|k|all[*k..].starts_with(&want)){if !waiting.is_empty(){share(spans,&waiting,&all[at..found]);waiting.clear();}at=found+want.len();}
    }
    if !waiting.is_empty(){share(spans,&waiting,&all[at..]);}
}

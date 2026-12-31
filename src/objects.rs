//! Shapes, charts, edited pictures and groups. The text control only stores a
//! picture of an object; the object itself is found again through a number that is
//! written into the first row of that picture's pixels, too faint to be seen.
use serde::{Serialize,Deserialize};
use std::{collections::HashMap,sync::{Arc,Mutex,OnceLock},ptr::{null,null_mut},io};
use std::result::Result::Ok;
use windows_sys::Win32::Graphics::GdiPlus::*;
use crate::{shapes::{self,D},charts::Chart,docx::Image};

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub struct Fill{pub on:bool,pub color:u32,pub to:Option<u32>,pub angle:i32,pub clear:i32}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub struct Line{pub on:bool,pub color:u32,/// Quarter points.
    pub width:i32,/// 0 solid, 1 dash, 2 dots, 3 dash and dot, 4 long dash.
    pub dash:u8,pub head:u8,pub tail:u8}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub struct Text{pub text:String,pub font:String,/// Half points.
    pub size:u16,pub color:u32,pub bold:bool,pub italic:bool,/// 0 left or top, 1 centre, 2 right or bottom.
    pub align:u8,pub valign:u8,/// Original markup while the words are unchanged.
    pub raw:String,pub vertical:bool,
    /// Looks of single words; empty while all of the text looks the same.
    #[serde(default)]pub spans:Vec<Span>,/// Alignment of each paragraph where they differ.
    #[serde(default)]pub paras:Vec<u8>,/// The box becomes taller with its text.
    #[serde(default)]pub grow:bool,/// Height of the lines in percent, and space before paragraphs in twips; 0 is usual.
    #[serde(default)]pub lead:i32,#[serde(default)]pub gap:i32,/// Space to the edges: left, top, right, bottom.
    #[serde(default)]pub pad:Option<[i32;4]>,/// Degrees by which the words are turned inside their shape.
    #[serde(default)]pub turn:i32,/// Lines only end where the writer ended them.
    #[serde(default)]pub nowrap:bool}
/// A look for so many letters.
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub struct Span{pub len:usize,pub font:String,pub size:u16,pub color:u32,pub bold:bool,pub italic:bool,pub underline:bool,pub strike:bool}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub struct Shape{pub preset:String,pub adj:Vec<i32>,pub fill:Fill,pub line:Line,pub text:Text,pub shadow:bool,
    /// Outline of a shape without a preset: width, height, commands.
    pub free:Option<(f32,f32,Vec<Vec<f32>>)>}
/// Crop in thousandths of a percent: left, top, right, bottom. Light and contrast -100 to 100.
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub struct Picture{pub source:u64,pub crop:[i32;4],pub light:i32,pub contrast:i32,pub gray:bool,pub line:Line,pub shape:String,pub shadow:bool}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub struct Part{pub x:i32,pub y:i32,pub w:i32,pub h:i32,pub rot:f32,pub fh:bool,pub fv:bool,pub shape:Shape,/// A picture, chart or turned group in this place instead of the shape.
    #[serde(default)]pub inner:Option<Box<Object>>}
/// What an object is on a slide.
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]pub struct Tag{/// Kind of placeholder as in the file: title, body and so on; empty for others.
    pub ph:String,pub idx:u32,pub hint:String,/// Size the words go back to when there is room again.
    pub full:u16,/// Place in the order of appearance, from 1; 0 is there from the start.
    pub turn:u16,/// 1 appear, 2 fade, 3 fly in, 4 wipe. `with`: comes together with the one before.
    pub effect:u8,pub with:bool,/// Shown, but only its place can be changed.
    pub kept:bool,pub tie:Option<Box<Tie>>,/// A sound or a video behind the picture.
    #[serde(default)]pub media:Option<Box<crate::media::Clip>>}
/// Where an object came from, so that it is written back as it was.
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]pub struct Tie{pub pack:u64,pub part:String,pub xml:String,pub look:u64,pub shell:u64,pub geo:[i32;7]}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub enum Kind{/// A table in a cell of another table.
    Grid(crate::docx::preserve::nest::Grid),Equation(crate::equation::Equation),Shape(Shape),Chart(Chart),Picture(Picture),
    /// Drawing units, parts and the name of the diagram they came from.
    Group{w:i32,h:i32,parts:Vec<Part>,layout:String}}
pub const INLINE:u8=0;pub const BEHIND:u8=1;pub const FRONT:u8=2;/// Text flows around it in Word; shown in line here.
pub const AROUND:u8=3;
/// Position relations: 0 page, 1 margin, 2 paragraph. Alignments: 0 none, 1 start, 2 middle, 3 end.
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]pub struct Place{pub wrap:u8,pub x:i32,pub y:i32,pub hrel:u8,pub vrel:u8,pub halign:u8,pub valign:u8,pub z:i64,pub raw:[String;3]}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub struct Object{pub w:i32,pub h:i32,pub rot:f32,pub fh:bool,pub fv:bool,pub alt:String,pub place:Place,pub kind:Kind,#[serde(default)]pub tag:Tag}
impl Eq for Object{}
impl Default for Line{fn default()->Self{Self{on:true,color:0x1f3864,width:4,dash:0,head:0,tail:0}}}
impl Default for Fill{fn default()->Self{Self{on:true,color:0x4472c4,to:None,angle:90,clear:0}}}
impl Default for Text{fn default()->Self{Self{text:String::new(),font:"Calibri".into(),size:22,color:0xffffff,bold:false,italic:false,align:1,valign:1,raw:String::new(),vertical:false,spans:vec![],paras:vec![],grow:false,lead:0,gap:0,pad:None,turn:0,nowrap:false}}}
/// Names in the shape gallery that are a preset with settings.
pub fn preset_of(name:&str)->&str{match name{"arrow"|"doubleArrow"=>"straightConnector1","bentArrowConnector"=>"bentConnector3","curvedArrowConnector"=>"curvedConnector3",n=>n}}
impl Shape{
    pub fn named(name:&str)->Self{
        // A drawing starts out as a sample line, which the gallery shows.
        if name=="freehand"{return Self{free:Some((100.0,60.0,vec![vec![0.0,0.0,45.0,2.0,15.0,0.0,45.0,0.0,42.0,28.0,2.0,40.0,55.0,35.0,68.0,55.0,40.0,2.0,70.0,18.0,85.0,20.0,100.0,10.0]])),fill:Fill{on:false,..Fill::default()},line:Line{color:0x4472c4,width:9,..Line::default()},..Self::named("rect")};}
        let preset=preset_of(name).to_owned();let open=shapes::open(&preset);let mut s=Self{adj:vec![],fill:Fill{on:!open,..Fill::default()},line:Line::default(),text:Text::default(),shadow:false,free:None,preset};
        if open{s.line=Line{color:0x4472c4,width:6,..Line::default()};s.text.color=0;}
        if name.contains("rrow")&&open{s.line.tail=1;}if name=="doubleArrow"{s.line.head=1;}
        if name=="textBox"{s.fill=Fill{color:0xffffff,..Fill::default()};s.line=Line{color:0x7f7f7f,width:3,..Line::default()};s.text=Text{color:0,align:0,valign:0,grow:true,..Text::default()};}
        s
    }
}
impl Object{
    pub fn new(w:i32,h:i32,kind:Kind)->Self{Self{w,h,rot:0.0,fh:false,fv:false,alt:String::new(),place:Place::default(),kind,tag:Tag::default()}}
    pub fn floats(&self)->bool{self.place.wrap!=INLINE}
    pub fn shape_mut(&mut self)->Option<&mut Shape>{if let Kind::Shape(s)=&mut self.kind{Some(s)}else{None}}
    pub fn shape(&self)->Option<&Shape>{if let Kind::Shape(s)=&self.kind{Some(s)}else{None}}
    pub fn chart(&self)->Option<&Chart>{if let Kind::Chart(s)=&self.kind{Some(s)}else{None}}
    pub fn equation(&self)->Option<&crate::equation::Equation>{if let Kind::Equation(s)=&self.kind{Some(s)}else{None}}
    pub fn label(&self)->&'static str{if let Some(m)=&self.tag.media{return if m.video{"Video"}else{"Sound"};}match &self.kind{Kind::Shape(s) if s.free.is_some()=>"Drawing",Kind::Shape(s) if s.preset=="textBox"=>"Text box",Kind::Shape(s)=>shapes::name(&s.preset),Kind::Chart(_)=>"Chart",Kind::Equation(_)=>"Equation",Kind::Grid(_)=>"Table",Kind::Picture(_)=>"Picture",Kind::Group{layout,..}=>if layout.is_empty(){"Group"}else if layout=="table"{"Table"}else{"Diagram"}}}
}

/// Ready-made text boxes.
pub const BOXES:[&str;12]=["Plain","No outline","Shaded","Rounded","Note","Information","Warning","Quotation","Large heading","Dark","Side note","List"];
pub fn text_box(n:usize)->Object{
    let mut s=Shape::named(match n{3=>"roundRect",7=>"bracketPair",_=>"textBox"});let edge=|c,w|Line{on:true,color:c,width:w,..Line::default()};let paper=|c|Fill{on:true,color:c,to:None,angle:90,clear:0};let mut w=3600;
    let mut t=Text{color:0x202020,align:0,valign:0,grow:true,..Text::default()};
    let head=|t:&mut Text,title:&str,body:&str,c:u32|{t.text=format!("{title}\n{body}");let l=t.looks().remove(0);t.set_looks(vec![Span{len:title.chars().count()+1,bold:true,color:c,size:24,..l.clone()},Span{len:body.chars().count(),..l}]);};
    match n{
        1=>{s.line.on=false;s.fill.on=false;},2=>{s.line.on=false;s.fill=paper(0xe8eef8);},3=>{s.line=edge(0x2f6fd0,5);s.fill=paper(0xffffff);t.valign=1;},
        4=>{s.line=edge(0xe0b93a,3);s.fill=paper(0xfff6cf);head(&mut t,"Note","Write the note here.",0x7a5a00);},5=>{s.line=edge(0x2f6fd0,4);s.fill=paper(0xeaf2fd);head(&mut t,"Information","Write what the reader should know.",0x1f55a8);},
        6=>{s.line=edge(0xc0392b,4);s.fill=paper(0xfdeeec);head(&mut t,"Warning","Write what to watch out for.",0xa52a1e);},
        7=>{s.fill.on=false;s.line=edge(0x2f6fd0,9);w=5400;let q="\u{201c}Write the quotation here.\u{201d}";t.text=format!("{q}\nName of the author");let mut l=t.looks().remove(0);l.color=0x33435b;t.set_looks(vec![Span{len:q.chars().count()+1,italic:true,size:28,..l.clone()},Span{len:18,size:20,color:0x6b7685,..l}]);t.set_aligns(vec![1,1]);t.valign=1;},
        8=>{s.line.on=false;s.fill.on=false;w=7200;t.text="Large heading".into();t.size=72;t.bold=true;t.color=0x1f55a8;},9=>{s.line.on=false;s.fill=paper(0x22304a);t.color=0xffffff;t.text="Write the text here.".into();},
        10=>{s.line.on=false;s.fill.on=false;w=2880;t.size=18;t.italic=true;t.color=0x5b6472;t.text="Write a short remark here.".into();},
        11=>{s.line=edge(0x9aa4b2,3);s.fill=paper(0xffffff);let b=crate::box_text::BULLET;head(&mut t,"In short",&format!("{b}First point\n{b}Second point\n{b}Third point"),0x202020);},_=>{}}
    s.text=t;let mut o=Object::new(w,0,Kind::Shape(s));o.h=crate::box_text::needed(&o).max(if n<4{1000}else{0});o
}

// ---- registry
#[derive(Default)]struct Store{objects:HashMap<u64,Arc<Object>>,sources:HashMap<u64,Arc<Vec<u8>>>,images:HashMap<u64,Arc<Image>>}
fn store()->std::sync::MutexGuard<'static,Store>{static S:OnceLock<Mutex<Store>>=OnceLock::new();S.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner())}
fn hash(b:&[u8])->u64{b.iter().fold(0xcbf29ce484222325u64,|h,b|(h^*b as u64).wrapping_mul(0x100000001b3))}
/// Keep a picture file for as long as the program runs and return its number.
pub fn keep(png:&[u8])->u64{let id=hash(png);store().sources.entry(id).or_insert_with(||Arc::new(png.to_vec()));id}
pub fn source(id:u64)->Option<Arc<Vec<u8>>>{store().sources.get(&id).cloned()}
fn id_of(o:&Object)->u64{hash(&serde_json::to_vec(o).unwrap_or_default())}
const SIGN:[u8;8]=[3,0,3,1,2,3,0,1];
/// The object behind a picture that came back from the text control.
pub fn find(png:&[u8])->Option<Arc<Object>>{let row=first_row(png)?;if row.len()<40||row[..8]!=SIGN||row[8..40].iter().any(|v|*v>3){return None;}let id=row[8..40].iter().fold(0u64,|v,b|v<<2|*b as u64);store().objects.get(&id).cloned()}
/// Transparency of the first pixels of an RGBA picture.
fn first_row(png:&[u8])->Option<Vec<u8>>{
    use std::io::Read;if png.len()<40||png[24]!=8||png[25]!=6||png[28]!=0{return None;}let w=u32::from_be_bytes(png[16..20].try_into().ok()?) as usize;if w<40{return None;}
    let mut i=8;let mut data=vec![];while i+12<=png.len(){let n=u32::from_be_bytes(png[i..i+4].try_into().ok()?) as usize;if i+12+n>png.len(){break;}if &png[i+4..i+8]==b"IDAT"{data.push(&png[i+8..i+8+n]);if data.iter().map(|d|d.len()).sum::<usize>()>65536{break;}}i+=n+12;}
    let joined=data.concat();let mut z=flate2::read::ZlibDecoder::new(&joined[..]);let mut row=vec![0u8;1+4*40];z.read_exact(&mut row).ok()?;let f=row[0];let mut p=row[1..].to_vec();
    for i in 0..p.len(){let left=if i>=4{p[i-4]}else{0};p[i]=p[i].wrapping_add(match f{1|4=>left,3=>left/2,_=>0});}
    Some(p.chunks_exact(4).map(|c|c[3]).collect())
}
/// The picture that stands for an object in the text, and the object itself.
pub fn image(o:Object)->io::Result<Image>{
    if matches!(o.kind,Kind::Grid(_)){static EMPTY:OnceLock<Vec<u8>>=OnceLock::new();let png=EMPTY.get_or_init(||Pixels::new(40,2).and_then(|b|b.png(true)).unwrap_or_default()).clone();return Ok(Image{png,width:o.w,height:o.h,object:Some(Arc::new(o))});}
    let id=id_of(&o);if let Some(i)=store().images.get(&id){return Ok((**i).clone());}
    let mut o=o;let (w,h,png)=if o.floats(){(20,20,{let mut b=Pixels::new(40,2)?;b.sign(id);b.png(true)?})}else{
        let b=bounds(&o);let (w,h)=((b.2-b.0).round().max(20.0),(b.3-b.1).round().max(20.0));let k=(220.0/1440.0f32).min(2200.0/w).min(2200.0/h);let wide=((w*k).ceil()).max(40.0);
        // The mark needs a row of forty pixels; thin objects are stretched to it.
        let mut p=Pixels::new(wide as i32,(h*k).ceil().max(1.0) as i32+1)?;unsafe{p.draw(|g|{if w*k<40.0{GdipScaleWorldTransform(g,40.0/(w*k),1.0,MatrixOrderPrepend);}GdipTranslateWorldTransform(g,-b.0*k,-b.1*k+1.0,MatrixOrderPrepend);paint(g,&o,k);})?;}p.sign(id);(w as i32,h as i32,p.png(true)?)
    };
    if o.alt.len()>4000{o.alt.truncate(o.alt.char_indices().take(1000).last().map_or(0,|c|c.0));}
    let o=Arc::new(o);let img=Image{png,width:w,height:h,object:Some(o.clone())};let mut s=store();s.objects.insert(id,o);if s.images.len()>400{s.images.clear();}s.images.insert(id,Arc::new(img.clone()));Ok(img)
}

// ---- pixels
#[link(name="ole32")]unsafe extern "system"{fn CreateStreamOnHGlobal(h:*mut core::ffi::c_void,free:i32,s:*mut *mut core::ffi::c_void)->i32;}
#[link(name="kernel32")]unsafe extern "system"{fn GlobalAlloc(f:u32,n:usize)->*mut core::ffi::c_void;fn GlobalLock(h:*mut core::ffi::c_void)->*mut core::ffi::c_void;fn GlobalUnlock(h:*mut core::ffi::c_void)->i32;}
pub fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn bad(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
pub fn ready()->bool{static R:OnceLock<bool>=OnceLock::new();*R.get_or_init(||unsafe{let mut i:GdiplusStartupInput=std::mem::zeroed();i.GdiplusVersion=1;let mut t=0usize;GdiplusStartup(&mut t,&i,null_mut())==0})}
pub struct Loaded(pub *mut GpImage);
impl Drop for Loaded{fn drop(&mut self){unsafe{GdipDisposeImage(self.0);}}}
impl Loaded{
    pub fn open(bytes:&[u8])->io::Result<Self>{unsafe{
        if !ready(){return Err(bad("Pictures are unavailable."));}let h=GlobalAlloc(2,bytes.len().max(1));if h.is_null(){return Err(bad("Not enough memory for the picture."));}let p=GlobalLock(h);std::ptr::copy_nonoverlapping(bytes.as_ptr(),p as *mut u8,bytes.len());GlobalUnlock(h);
        let mut s=null_mut();if CreateStreamOnHGlobal(h,1,&mut s)<0{return Err(bad("Cannot read the picture."));}let mut i=null_mut();let r=GdipLoadImageFromStream(s,&mut i);
        let release:unsafe extern "system" fn(*mut core::ffi::c_void)->u32=std::mem::transmute(*(*(s as *const *const usize)).add(2));release(s);if r!=0||i.is_null(){return Err(bad("This picture format cannot be read."));}Ok(Self(i))
    }}
    pub fn size(&self)->(u32,u32){unsafe{let (mut w,mut h)=(0,0);GdipGetImageWidth(self.0,&mut w);GdipGetImageHeight(self.0,&mut h);(w,h)}}
}
pub struct Pixels{pub w:i32,pub h:i32,/// Straight BGRA.
    pub data:Vec<u8>}
impl Pixels{
    pub fn new(w:i32,h:i32)->io::Result<Self>{if w<1||h<1||w as i64*h as i64>40_000_000{return Err(bad("The picture is too large."));}Ok(Self{w,h,data:vec![0;(w*h*4) as usize]})}
    pub unsafe fn draw(&mut self,f:impl FnOnce(*mut GpGraphics))->io::Result<()>{unsafe{
        if !ready(){return Err(bad("Drawing is unavailable."));}let mut b=null_mut();if GdipCreateBitmapFromScan0(self.w,self.h,self.w*4,0x26200A,self.data.as_mut_ptr(),&mut b)!=0{return Err(bad("Cannot draw."));}let mut g=null_mut();
        if GdipGetImageGraphicsContext(b as *mut GpImage,&mut g)!=0{GdipDisposeImage(b as *mut GpImage);return Err(bad("Cannot draw."));}smooth(g);f(g);GdipFlush(g,1);GdipDeleteGraphics(g);GdipDisposeImage(b as *mut GpImage);Ok(())
    }}
    fn sign(&mut self,id:u64){for (i,v) in SIGN.iter().copied().chain((0..32).rev().map(|k|(id>>(2*k)&3) as u8)).enumerate(){self.data[i*4..i*4+4].copy_from_slice(&[0,0,0,v]);}}
    pub fn png(&self,alpha:bool)->io::Result<Vec<u8>>{use std::io::Write;let n=if alpha{4}else{3};let mut raw=Vec::with_capacity((self.w as usize*n+1)*self.h as usize);
        // Rows are stored as differences to the row above, which compresses flat colour well.
        let line=self.w as usize*4;let zero=vec![0u8;line];for y in 0..self.h as usize{let row=&self.data[y*line..(y+1)*line];let up=if y==0{&zero[..]}else{&self.data[(y-1)*line..y*line]};raw.push(2);for (p,q) in row.chunks_exact(4).zip(up.chunks_exact(4)){raw.extend([p[2].wrapping_sub(q[2]),p[1].wrapping_sub(q[1]),p[0].wrapping_sub(q[0])]);if alpha{raw.push(p[3].wrapping_sub(q[3]));}}}
        let mut z=flate2::write::ZlibEncoder::new(Vec::new(),flate2::Compression::new(5));z.write_all(&raw)?;let data=z.finish()?;let mut out=b"\x89PNG\r\n\x1a\n".to_vec();let mut head=vec![];head.extend((self.w as u32).to_be_bytes());head.extend((self.h as u32).to_be_bytes());head.extend([8,if alpha{6}else{2},0,0,0]);
        for (t,d) in [(b"IHDR",&head[..]),(b"IDAT",&data[..]),(b"IEND",&[][..])]{out.extend((d.len() as u32).to_be_bytes());let at=out.len();out.extend(t);out.extend(d);let c=crc(&out[at..]);out.extend(c.to_be_bytes());}Ok(out)}
    /// Premultiplied, as the window drawing functions expect it.
    pub fn premultiplied(&self)->Vec<u8>{let mut v=self.data.clone();for p in v.chunks_exact_mut(4){let a=p[3] as u32;for c in &mut p[..3]{*c=((*c as u32*a+127)/255) as u8;}}v}
}
fn crc(b:&[u8])->u32{static T:OnceLock<[u32;256]>=OnceLock::new();let t=T.get_or_init(||{let mut t=[0;256];for (i,v) in t.iter_mut().enumerate(){let mut c=i as u32;for _ in 0..8{c=(c>>1)^(0xedb88320u32&0u32.wrapping_sub(c&1));}*v=c;}t});!b.iter().fold(!0u32,|c,b|t[((c^*b as u32)&255) as usize]^(c>>8))}
pub unsafe fn smooth(g:*mut GpGraphics){unsafe{GdipSetSmoothingMode(g,SmoothingModeAntiAlias8x8);GdipSetPixelOffsetMode(g,PixelOffsetModeHalf);GdipSetInterpolationMode(g,InterpolationModeHighQualityBicubic);GdipSetTextRenderingHint(g,TextRenderingHintAntiAliasGridFit);}}
/// Any common picture file as a PNG within the size limits of a document.
pub fn to_png(bytes:&[u8])->io::Result<Vec<u8>>{
    if let Ok((w,h))=crate::docx::pictures::dimensions(bytes)&&w<=4096&&h<=4096{return Ok(bytes.to_vec());}
    let i=Loaded::open(bytes)?;let (w,h)=i.size();if w==0||h==0||w>30000||h>30000{return Err(bad("This picture is damaged or too large."));}
    let mut top=2000.0f64;loop{let k=(top/w as f64).min(top/h as f64).min(1.0);let mut p=Pixels::new((w as f64*k).round().max(1.0) as i32,(h as f64*k).round().max(1.0) as i32)?;let (pw,ph)=(p.w,p.h);unsafe{p.draw(|g|{stretch(g,i.0,(0.0,0.0,w as f32,h as f32),(0.0,0.0,pw as f32,ph as f32),null());})?;}
        let alpha=p.data.chunks_exact(4).any(|c|c[3]<250);let png=p.png(alpha)?;if png.len()<=crate::docx::pictures::MAX_PNG{return Ok(png);}top*=0.75;if top<200.0{return Err(bad("This picture is too large."));}}
}
unsafe fn stretch(g:*mut GpGraphics,i:*mut GpImage,s:(f32,f32,f32,f32),d:(f32,f32,f32,f32),a:*const GpImageAttributes){unsafe{
    // Without mirrored edges the border pixels would fade out.
    let mut own=null_mut();let a=if a.is_null(){GdipCreateImageAttributes(&mut own);own as *const GpImageAttributes}else{a};GdipSetImageAttributesWrapMode(a as *mut GpImageAttributes,WrapModeTileFlipXY,0,0);
    GdipDrawImageRectRect(g,i,d.0,d.1,d.2,d.3,s.0,s.1,s.2,s.3,UnitPixel,a,0,null_mut());if !own.is_null(){GdipDisposeImageAttributes(own);}
}}

// ---- drawing
pub struct Brush(pub *mut GpBrush);impl Drop for Brush{fn drop(&mut self){if !self.0.is_null(){unsafe{GdipDeleteBrush(self.0);}}}}
pub struct Pen(pub *mut GpPen);impl Drop for Pen{fn drop(&mut self){if !self.0.is_null(){unsafe{GdipDeletePen(self.0);}}}}
pub struct Outline(pub *mut GpPath);impl Drop for Outline{fn drop(&mut self){if !self.0.is_null(){unsafe{GdipDeletePath(self.0);}}}}
pub fn argb(c:u32,clear:i32)->u32{(255-255*clear.clamp(0,100) as u32/100)<<24|c&0xffffff}
pub unsafe fn solid(c:u32)->Brush{unsafe{let mut b=null_mut();GdipCreateSolidFill(c,&mut b);Brush(b as *mut GpBrush)}}
pub unsafe fn pen(c:u32,w:f32)->Pen{unsafe{let mut p=null_mut();GdipCreatePen1(c,w,UnitWorld,&mut p);GdipSetPenLineJoin(p,LineJoinRound);Pen(p)}}
pub unsafe fn outline(d:&[D],k:f32)->Outline{unsafe{
    let mut p=null_mut();GdipCreatePath(FillModeAlternate,&mut p);let (mut x,mut y)=(0.0,0.0);
    for d in d{match *d{D::M(a,b)=>{GdipStartPathFigure(p);(x,y)=(a*k,b*k);},D::L(a,b)=>{let (a,b)=(a*k,b*k);GdipAddPathLine(p,x,y,a,b);(x,y)=(a,b);},D::C(a,b,c,d,e,f)=>{GdipAddPathBezier(p,x,y,a*k,b*k,c*k,d*k,e*k,f*k);(x,y)=(e*k,f*k);},D::Z=>{GdipClosePathFigure(p);}}}
    Outline(p)
}}
fn tone(c:u32,shade:i8)->u32{let t=if shade<0{0}else{255};let k=shade.unsigned_abs() as u32;let f=|s:u32|{let v=c>>s&255;(v*(100-k)+t*k)/100};f(16)<<16|f(8)<<8|f(0)}
/// Outlines in the units of the box.
pub fn paths(s:&Shape,w:f32,h:f32)->Vec<shapes::Path>{
    if let Some((fw,fh,list))=&s.free{let (kx,ky)=(w/fw.max(1.0),h/fh.max(1.0));return list.iter().map(|p|{let mut d=vec![];let mut i=0;while i<p.len(){let v=|n:usize|p.get(i+n).copied().unwrap_or(0.0);match p[i] as i32{0=>{d.push(D::M(v(1)*kx,v(2)*ky));i+=3;},1=>{d.push(D::L(v(1)*kx,v(2)*ky));i+=3;},2=>{d.push(D::C(v(1)*kx,v(2)*ky,v(3)*kx,v(4)*ky,v(5)*kx,v(6)*ky));i+=7;},_=>{d.push(D::Z);i+=1;}}}shapes::Path{d,fill:true,stroke:true,shade:0}}).collect();}
    shapes::geometry(&s.preset,w,h,&s.adj)
}
fn turned(x:f32,y:f32,w:f32,h:f32,rot:f32,fh:bool,fv:bool)->(f32,f32){let (mut x,mut y)=(x-w/2.0,y-h/2.0);if fh{x=-x;}if fv{y=-y;}let (s,c)=rot.to_radians().sin_cos();(w/2.0+x*c-y*s,h/2.0+x*s+y*c)}
/// Maps a point on the page, relative to the box, back into the unturned box.
pub fn unturned(o:&Object,x:f32,y:f32)->(f32,f32){let (w,h)=(o.w as f32,o.h as f32);let (x,y)=(x-w/2.0,y-h/2.0);let (s,c)=(-o.rot).to_radians().sin_cos();let (mut x,mut y)=(x*c-y*s,x*s+y*c);if o.fh{x=-x;}if o.fv{y=-y;}(x+w/2.0,y+h/2.0)}
pub fn turn(o:&Object,x:f32,y:f32)->(f32,f32){turned(x,y,o.w as f32,o.h as f32,o.rot,o.fh,o.fv)}
/// Everything the drawing covers, relative to the box, in twips.
pub fn bounds(o:&Object)->(f32,f32,f32,f32){
    let (w,h)=(o.w as f32,o.h as f32);let mut b=(f32::MAX,f32::MAX,f32::MIN,f32::MIN);let mut add=|x:f32,y:f32|{let (x,y)=turned(x,y,w,h,o.rot,o.fh,o.fv);b=(b.0.min(x),b.1.min(y),b.2.max(x),b.3.max(y));};
    for (x,y) in [(0.0,0.0),(w,0.0),(w,h),(0.0,h)]{add(x,y);}
    let mut pad=0.0f32;let mut shadow=false;
    let mut shape=|s:&Shape|{if s.line.on{let t=s.line.width as f32*5.0;pad=pad.max(if s.line.head+s.line.tail>0{t*2.5+20.0}else{t/2.0});}shadow|=s.shadow;};
    match &o.kind{Kind::Shape(s)=>{shape(s);let v=crate::box_text::spill(s,w,h);if v!=[0.0;4]{for (x,y) in [(-v[2],-v[0]),(w+v[3],-v[0]),(w+v[3],h+v[1]),(-v[2],h+v[1])]{add(x,y);}}for p in paths(s,w,h){for d in p.d{match d{D::M(x,y)|D::L(x,y)=>add(x,y),D::C(_,_,_,_,x,y)=>add(x,y),D::Z=>{}}}}},Kind::Grid(_)=>{},Kind::Group{parts,w:gw,h:gh,..}=>{let k=(w/(*gw).max(1) as f32,h/(*gh).max(1) as f32);for p in parts{if p.inner.is_none(){shape(&p.shape);if p.rot==0.0{let v=crate::box_text::spill(&p.shape,p.w as f32,p.h as f32);if v!=[0.0;4]{let (a,b,c,d)=((p.x as f32-v[2])*k.0,(p.y as f32-v[0])*k.1,((p.x+p.w) as f32+v[3])*k.0,((p.y+p.h) as f32+v[1])*k.1);for (x,y) in [(a,b),(c,b),(c,d),(a,d)]{add(x,y);}}}}}},Kind::Picture(p)=>{if p.line.on{pad=p.line.width as f32*2.5;}shadow=p.shadow;},Kind::Chart(_)|Kind::Equation(_)=>{}}
    let s=if shadow{90.0}else{0.0};(b.0-pad,b.1-pad,b.2+pad+s,b.3+pad+s)
}
unsafe fn figure(g:*mut GpGraphics,s:&Shape,w:f32,h:f32,k:f32,upright:f32){unsafe{
    let list=paths(s,w,h);
    if s.shadow{let mut st=0;GdipSaveGraphics(g,&mut st);GdipTranslateWorldTransform(g,45.0*k,45.0*k,MatrixOrderAppend);for (grow,a) in [(60.0,14u32),(35.0,20),(12.0,26)]{let b=solid(a<<24);let p=pen(a<<24,grow*k);for q in list.iter().filter(|q|q.fill&&s.fill.on||q.stroke){let o=outline(&q.d,k);if q.fill&&s.fill.on{GdipFillPath(g,b.0,o.0);}else{GdipDrawPath(g,p.0,o.0);}}}GdipRestoreGraphics(g,st);}
    for q in &list{let o=outline(&q.d,k);
        if q.fill&&s.fill.on{let f=&s.fill;let c=argb(tone(f.color,q.shade),f.clear);let b=match f.to{Some(to)=>{let mut b=null_mut();let r=RectF{X:-1.0,Y:-1.0,Width:w*k+2.0,Height:h*k+2.0};GdipCreateLineBrushFromRectWithAngle(&r,c,argb(tone(to,q.shade),f.clear),f.angle as f32,1,WrapModeTileFlipXY,&mut b);Brush(b as *mut GpBrush)},None=>solid(c)};GdipFillPath(g,b.0,o.0);}
        if q.stroke&&s.line.on{let p=stroke(&s.line,k);GdipDrawPath(g,p.0,o.0);}}
    let t=&s.text;if !t.text.trim().is_empty(){
        let f=shapes::text_box(&s.preset);let (ix,iy)=crate::box_text::INSET;let r=((w*f.0+ix)*k,(h*f.1+iy)*k,((w*(f.2-f.0)-2.0*ix).max(60.0))*k,((h*(f.3-f.1)-2.0*iy).max(60.0))*k);
        // Text is never mirrored; a vertical flip turns it upside down.
        let mut st=0;GdipSaveGraphics(g,&mut st);if upright!=0.0{let (x,y)=(w*k/2.0,h*k/2.0);GdipTranslateWorldTransform(g,x,y,MatrixOrderPrepend);GdipScaleWorldTransform(g,upright,1.0,MatrixOrderPrepend);GdipTranslateWorldTransform(g,-x,-y,MatrixOrderPrepend);}
        if t.turn!=0{let (x,y)=(w*k*(f.0+f.2)/2.0,h*k*(f.1+f.3)/2.0);GdipTranslateWorldTransform(g,x,y,MatrixOrderPrepend);GdipRotateWorldTransform(g,t.turn as f32,MatrixOrderPrepend);GdipTranslateWorldTransform(g,-x,-y,MatrixOrderPrepend);}
        if t.rich(){let i=t.edges();crate::box_text::draw(g,t,(w*f.0+i.0,h*f.1+i.1,(w*(f.2-f.0)-i.0-i.2).max(60.0),(h*(f.3-f.1)-i.1-i.3).max(60.0)),k);}else{write(g,&t.text,r,&t.font,t.size as f32*10.0*k,if t.bold{1}else{0}|if t.italic{2}else{0},argb(t.color,0),t.align,t.valign,true);}GdipRestoreGraphics(g,st);
    }
}}
unsafe fn stroke(l:&Line,k:f32)->Pen{unsafe{
    let w=(l.width as f32*5.0*k).max(0.6);let p=pen(argb(l.color,0),w);if l.dash>0{GdipSetPenDashStyle(p.0,match l.dash{1=>DashStyleDash,2=>DashStyleDot,3=>DashStyleDashDot,_=>DashStyleDash});if l.dash==4{let d=[8.0f32,3.0];GdipSetPenDashArray(p.0,d.as_ptr(),2);}}
    for (n,head) in [(l.head,true),(l.tail,false)]{if n==0{continue;}if n==3||n==4{let c=if n==3{LineCapRoundAnchor}else{LineCapDiamondAnchor};if head{GdipSetPenStartCap(p.0,c);}else{GdipSetPenEndCap(p.0,c);}continue;}
        let mut c=null_mut();let size=if l.width<8{4.5}else{3.0};GdipCreateAdjustableArrowCap(size,size,(n==1) as i32,&mut c);if head{GdipSetPenCustomStartCap(p.0,c as *mut GpCustomLineCap);}else{GdipSetPenCustomEndCap(p.0,c as *mut GpCustomLineCap);}GdipDeleteCustomLineCap(c as *mut GpCustomLineCap);}p
}}
pub unsafe fn typeface(font:&str)->*mut GpFontFamily{unsafe{let mut f=null_mut();if GdipCreateFontFamilyFromName(wide(font).as_ptr(),null_mut(),&mut f)!=0||f.is_null(){GdipGetGenericFontFamilySansSerif(&mut f);}f}}
#[allow(clippy::too_many_arguments)]
pub unsafe fn write(g:*mut GpGraphics,t:&str,r:(f32,f32,f32,f32),font:&str,size:f32,style:i32,color:u32,align:u8,valign:u8,wrap:bool){unsafe{
    let fam=typeface(font);let mut f=null_mut();if GdipCreateFont(fam,size.max(1.0),style,UnitWorld,&mut f)!=0{GdipDeleteFontFamily(fam);return;}let mut sf=null_mut();GdipCreateStringFormat(if wrap{0x4000}else{0x5000},0,&mut sf);GdipSetStringFormatAlign(sf,align as i32);GdipSetStringFormatLineAlign(sf,valign as i32);if !wrap{GdipSetStringFormatTrimming(sf,StringTrimmingEllipsisCharacter);}
    let b=solid(color);let w=wide(&t.replace("\r\n","\n").replace('\r',"\n"));let q=RectF{X:r.0,Y:r.1,Width:r.2,Height:r.3};GdipDrawString(g,w.as_ptr(),-1,f,&q,sf,b.0);GdipDeleteStringFormat(sf);GdipDeleteFont(f);GdipDeleteFontFamily(fam);
}}
/// Width and height of text on one line, or wrapped to a width.
pub unsafe fn measure(g:*mut GpGraphics,t:&str,font:&str,size:f32,style:i32,width:Option<f32>)->(f32,f32){unsafe{
    let fam=typeface(font);let mut f=null_mut();if GdipCreateFont(fam,size.max(1.0),style,UnitWorld,&mut f)!=0{GdipDeleteFontFamily(fam);return(0.0,0.0);}let w=wide(t);let q=RectF{X:0.0,Y:0.0,Width:width.unwrap_or(100000.0),Height:100000.0};let mut b:RectF=std::mem::zeroed();GdipMeasureString(g,w.as_ptr(),-1,f,&q,null(),&mut b,null_mut(),null_mut());GdipDeleteFont(f);GdipDeleteFontFamily(fam);(b.Width,b.Height)
}}
unsafe fn turned_frame(g:*mut GpGraphics,w:f32,h:f32,rot:f32,fh:bool,fv:bool){unsafe{if rot!=0.0||fh||fv{GdipTranslateWorldTransform(g,w/2.0,h/2.0,MatrixOrderPrepend);GdipRotateWorldTransform(g,rot,MatrixOrderPrepend);GdipScaleWorldTransform(g,if fh{-1.0}else{1.0},if fv{-1.0}else{1.0},MatrixOrderPrepend);GdipTranslateWorldTransform(g,-w/2.0,-h/2.0,MatrixOrderPrepend);}}}
/// Draw at the origin of the current transformation, `k` pixels for each twip.
pub unsafe fn paint(g:*mut GpGraphics,o:&Object,k:f32){unsafe{
    let mut st=0;GdipSaveGraphics(g,&mut st);let (w,h)=(o.w as f32,o.h as f32);turned_frame(g,w*k,h*k,o.rot,o.fh,o.fv);let up=|fh:bool|if fh{-1.0}else{0.0};
    match &o.kind{
        Kind::Shape(s)=>figure(g,s,w,h,k,up(o.fh)),
        Kind::Chart(c)=>crate::charts::paint(g,c,w*k,h*k,k*15.0),
        Kind::Picture(p)=>picture(g,p,w,h,k),
        Kind::Grid(_)=>{},Kind::Equation(e)=>crate::equation::paint(g,e,w*k,h*k),
        Kind::Group{w:gw,h:gh,parts,..}=>{let (kx,ky)=(w/(*gw).max(1) as f32,h/(*gh).max(1) as f32);for p in parts{let mut s2=0;GdipSaveGraphics(g,&mut s2);let (pw,ph)=(p.w as f32*kx,p.h as f32*ky);GdipTranslateWorldTransform(g,p.x as f32*kx*k,p.y as f32*ky*k,MatrixOrderPrepend);if let Some(i)=&p.inner{let mut i=(**i).clone();i.w=pw.round().max(1.0) as i32;i.h=ph.round().max(1.0) as i32;i.rot=p.rot;i.fh=p.fh;i.fv=p.fv;paint(g,&i,k);}else{turned_frame(g,pw*k,ph*k,p.rot,p.fh,p.fv);figure(g,&p.shape,pw,ph,k,up(p.fh!=o.fh));}GdipRestoreGraphics(g,s2);}}
    }
    GdipRestoreGraphics(g,st);
}}
unsafe fn picture(g:*mut GpGraphics,p:&Picture,w:f32,h:f32,k:f32){unsafe{
    let Some(bytes)=source(p.source) else{return};let Ok(i)=Loaded::open(&bytes) else{return};let (iw,ih)=i.size();let (iw,ih)=(iw as f32,ih as f32);let c=p.crop.map(|v|v as f32/100000.0);let src=(iw*c[0],ih*c[1],iw*(1.0-c[0]-c[2]).max(0.01),ih*(1.0-c[1]-c[3]).max(0.01));
    let shape=shapes::geometry(if p.shape.is_empty(){"rect"}else{&p.shape},w,h,&[]);
    if p.shadow{for (grow,a) in [(60.0,14u32),(35.0,20),(12.0,26)]{let mut st=0;GdipSaveGraphics(g,&mut st);GdipTranslateWorldTransform(g,45.0*k,45.0*k,MatrixOrderAppend);let o=outline(&shape[0].d,k);let b=solid(a<<24);let q=pen(a<<24,grow*k);GdipFillPath(g,b.0,o.0);GdipDrawPath(g,q.0,o.0);GdipRestoreGraphics(g,st);}}
    let mut st=0;GdipSaveGraphics(g,&mut st);if !p.shape.is_empty()&&p.shape!="rect"{let o=outline(&shape[0].d,k);GdipSetClipPath(g,o.0,CombineModeIntersect);}
    let mut a=null_mut();if p.light!=0||p.contrast!=0||p.gray{GdipCreateImageAttributes(&mut a);let ct=if p.contrast>=0{1.0+p.contrast as f32/50.0}else{1.0+p.contrast as f32/100.0};let off=0.5*(1.0-ct)+p.light as f32/100.0;let mut m:ColorMatrix=std::mem::zeroed();let gray=[0.299f32,0.587,0.114];for r in 0..3{for c in 0..3{m.m[r*5+c]=ct*if p.gray{gray[r]}else if r==c{1.0}else{0.0};}m.m[20+r]=off;}m.m[18]=1.0;m.m[24]=1.0;GdipSetImageAttributesColorMatrix(a,ColorAdjustTypeDefault,1,&m,null(),ColorMatrixFlagsDefault);}
    stretch(g,i.0,src,(0.0,0.0,w*k,h*k),a);if !a.is_null(){GdipDisposeImageAttributes(a);}GdipRestoreGraphics(g,st);
    if p.line.on{let o=outline(&shape[0].d,k);let q=stroke(&p.line,k);GdipDrawPath(g,q.0,o.0);}
}}
/// Pixels of an object with everything around its box, at `k` pixels for each twip.
pub fn pixels(o:&Object,k:f32)->io::Result<Pixels>{if let Kind::Grid(g)=o.kind{return crate::docx::preserve::nest::pixels(g,k).ok_or_else(||bad("The table is missing."));}let b=bounds(o);let k=k.min(3000.0/(b.2-b.0).max(1.0)).min(3000.0/(b.3-b.1).max(1.0));let mut p=Pixels::new(((b.2-b.0)*k).ceil().max(1.0) as i32,((b.3-b.1)*k).ceil().max(1.0) as i32)?;unsafe{p.draw(|g|{GdipTranslateWorldTransform(g,-b.0*k,-b.1*k,MatrixOrderPrepend);paint(g,o,k);})?;}Ok(p)}
pub fn picture_object(img:&Image)->Object{Object::new(img.width,img.height,Kind::Picture(Picture{source:keep(&img.png),crop:[0;4],light:0,contrast:0,gray:false,line:Line{on:false,color:0,width:4,..Line::default()},shape:String::new(),shadow:false}))}

// ---- diagrams
pub const DIAGRAMS:[(&str,&str);9]=[("process","Process"),("chevrons","Chevron process"),("list","Vertical list"),("blocks","Block list"),("cycle","Cycle"),("hierarchy","Organisation chart"),("pyramid","Pyramid"),("venn","Overlapping circles"),("matrix","Matrix")];
pub fn diagram(layout:&str,items:&[String],colors:&[u32])->Object{
    let n=items.len().clamp(1,12);let (gw,gh)=(9000i32,if matches!(layout,"process"|"chevrons"){2600}else if layout=="hierarchy"{4200}else{5000});let mut parts:Vec<Part>=vec![];
    let color=|i:usize|colors[i%colors.len()];let make=|preset:&str,i:usize,text:bool|{let mut s=Shape::named(preset);s.fill.color=color(i);s.line=Line{color:0xffffff,width:6,..Line::default()};if text{s.text.text=items.get(i).cloned().unwrap_or_default();s.text.size=if n>6{18}else{24};}s};
    let part=|x:f32,y:f32,w:f32,h:f32,shape:Shape|Part{x:x as i32,y:y as i32,w:w as i32,h:h as i32,rot:0.0,fh:false,fv:false,shape,inner:None};let (w,h)=(gw as f32,gh as f32);let m=n as f32;
    match layout{
        "chevrons"=>{let step=w/(m+0.12*(m-1.0).max(0.0)*0.0);for i in 0..n{let mut s=make(if i==0{"homePlate"}else{"chevron"},i,true);s.adj=vec![30000];parts.push(part(i as f32*step,h*0.15,step*1.08-if i+1==n{step*0.08}else{0.0},h*0.7,s));}}
        "list"=>{let r=h/m;for i in 0..n{let mut s=make("roundRect",i,true);s.text.align=0;parts.push(part(0.0,i as f32*r+r*0.06,w,r*0.88,s));}}
        "blocks"=>{let cols=(m.sqrt().ceil()).max(1.0);let rows=(m/cols).ceil();let (cw,rh)=(w/cols,h/rows);for i in 0..n{let (c,r)=(i as f32%cols,(i as f32/cols).floor());let left=if r+1.0==rows{(cols*rows-m)*cw/2.0}else{0.0};parts.push(part(left+c*cw+cw*0.04,r*rh+rh*0.05,cw*0.92,rh*0.9,make("rect",i,true)));}}
        "cycle"=>{let (bw,bh)=(w*0.27,h*0.2);let (rx,ry)=((w-bw)/2.0,(h-bh)/2.0);let at=|t:f32|{let a=(-90.0+360.0*t/m).to_radians();(w/2.0+rx*a.cos(),h/2.0+ry*a.sin())};
            for i in 0..n{let (x,y)=at(i as f32);if n>1{let (x1,y1)=at(i as f32+0.5);let (u,v)=(at(i as f32+0.45),at(i as f32+0.55));let mut s=make("rightArrow",i,false);s.fill.color=0xa6a6a6;s.line.on=false;let mut p=part(x1-260.0,y1-210.0,520.0,420.0,s);p.rot=(v.1-u.1).atan2(v.0-u.0).to_degrees();parts.push(p);}parts.push(part(x-bw/2.0,y-bh/2.0,bw,bh,make("roundRect",i,true)));}}
        "hierarchy"=>{let k=(n-1).max(1) as f32;let (bw,bh)=(w*0.32,h*0.3);let cw=w/k;let line=|x:f32,y:f32,w:f32,h:f32|{let mut s=Shape::named("line");s.line=Line{color:0x8c8c8c,width:6,..Line::default()};part(x,y,w,h,s)};let mid=h*0.5;
            if n>1{parts.push(line(w/2.0,bh,0.0,mid-bh));if n>2{parts.push(line(cw/2.0,mid,w-cw,0.0));}for i in 0..n-1{parts.push(line(cw*(i as f32+0.5),mid,0.0,h*0.7-mid));}}
            parts.push(part((w-bw)/2.0,0.0,bw,bh,make("roundRect",0,true)));for i in 1..n{parts.push(part(cw*(i as f32-1.0)+cw*0.05,h*0.7,cw*0.9,bh,make("roundRect",i,true)));}}
        "pyramid"=>{for i in 0..n{let (a,b)=(i as f32/m,(i as f32+1.0)/m);let ww=w*0.9*b;let hh=h/m;let mut s=make(if i==0{"triangle"}else{"trapezoid"},i,true);if i>0{let cut=(w*0.9*(b-a))/2.0;s.adj=vec![(cut/ww.min(hh)*100000.0) as i32];}parts.push(part((w-ww)/2.0,h*a,ww,hh,s));}}
        "venn"=>{let d=(h*0.62).min(w*0.5);for i in 0..n{let a=(-90.0+360.0*i as f32/m).to_radians();let r=if n==1{0.0}else{d*0.32};let mut s=make("ellipse",i,true);s.fill.clear=45;s.line.on=false;s.text.color=0x202020;parts.push(part(w/2.0+r*a.cos()*1.1-d/2.0,h/2.0+r*a.sin()-d/2.0,d,d,s));}}
        "matrix"=>{for i in 0..4{let (c,r)=((i%2) as f32,(i/2) as f32);parts.push(part(c*w/2.0+w*0.01,r*h/2.0+h*0.015,w*0.48,h*0.47,make("roundRect",i,true)));}}
        _=>{let gap=0.28;let bw=w/(m+gap*(m-1.0));for i in 0..n{let x=i as f32*bw*(1.0+gap);parts.push(part(x,h*0.18,bw,h*0.64,make("roundRect",i,true)));if i+1<n{let mut s=make("rightArrow",i,false);s.fill.color=0xa6a6a6;s.line.on=false;parts.push(part(x+bw*1.04,h*0.5-bw*0.1,bw*gap-bw*0.08,bw*0.2,s));}}}
    }
    Object::new(gw,gh,Kind::Group{w:gw,h:gh,parts,layout:layout.into()})
}
/// Texts of a diagram in order.
pub fn items(parts:&[Part])->Vec<String>{parts.iter().filter(|p|!shapes::connector(&p.shape.preset)&&p.shape.fill.color!=0xa6a6a6).map(|p|p.shape.text.text.clone()).collect()}

#[cfg(test)]mod tests{use super::*;
    #[test]fn objects_are_found_again_through_their_picture(){
        let mut o=Object::new(3000,1800,Kind::Shape(Shape::named("roundRect")));let img=image(o.clone()).unwrap();assert_eq!(*find(&img.png).unwrap(),o);assert!(img.width>=3000&&img.width<3100);
        o.rot=90.0;let t=image(o.clone()).unwrap();assert!((t.width-1800).abs()<100&&(t.height-3000).abs()<100);o.place.wrap=FRONT;let f=image(o.clone()).unwrap();assert_eq!((f.width,f.height),(20,20));assert_eq!(*find(&f.png).unwrap(),o);assert!(find(&crate::docx::pictures::sample()).is_none());
        for (x,y) in [(100.0,50.0),(2900.0,1700.0)]{let (a,b)=turn(&o,x,y);let (c,d)=unturned(&o,a,b);assert!((c-x).abs()<1.0&&(d-y).abs()<1.0);}
    }
    /// Contact sheets for looking at.
    #[test]fn contact_sheet(){let Some(dir)=std::env::var_os("OFFICE_OBJECT_PREVIEW") else{return};let dir=std::path::PathBuf::from(dir);let mut p=Pixels::new(1500,1150).unwrap();p.data.fill(255);unsafe{p.draw(|g|{let mut i=0;for gr in shapes::GROUPS{for (n,label) in gr.shapes{let (x,y)=((i%14) as f32*106.0+8.0,(i/14) as f32*112.0+8.0);let mut s=0;GdipSaveGraphics(g,&mut s);GdipTranslateWorldTransform(g,x,y,MatrixOrderPrepend);let mut sh=Shape::named(n);if sh.preset=="textBox"{sh.text.text="Text".into();}paint(g,&Object::new(1300,1000,Kind::Shape(sh)),0.066);GdipRestoreGraphics(g,s);write(g,label,(x-8.0,y+74.0,106.0,24.0),"Segoe UI",10.0,0,0xff333333,1,0,false);i+=1;}}}).unwrap();}std::fs::write(dir.join("shapes.png"),p.png(false).unwrap()).unwrap();
        let mut p=Pixels::new(1500,1200).unwrap();p.data.fill(255);unsafe{p.draw(|g|{for (i,(n,_)) in DIAGRAMS.iter().enumerate(){let o=diagram(n,&["Plan","Design","Build","Launch"].map(String::from),&crate::charts::PALETTES[0].1);let mut s=0;GdipSaveGraphics(g,&mut s);GdipTranslateWorldTransform(g,(i%3) as f32*500.0+10.0,(i/3) as f32*400.0+20.0,MatrixOrderPrepend);paint(g,&o,0.052);GdipRestoreGraphics(g,s);}}).unwrap();}std::fs::write(dir.join("diagrams.png"),p.png(false).unwrap()).unwrap();
    }
}

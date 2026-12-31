//! Draws laid-out pages. `k` is pixels for each twip; the corner of the sheet stands at `x`,`y` in pixels.
use crate::{docx::Style,objects::{self,BEHIND},text_lines::Shaper,text_pages::Page,text_store::Store};
use std::{collections::HashMap,ops::Range,ptr::null_mut};
use windows_sys::Win32::{Foundation::*,Graphics::Gdi::*};
/// Marked text, and what stands on another ground than white paper.
#[derive(Default,Clone)]pub struct Look{pub marked:Option<Range<usize>>,/// Objects drawn by someone else.
    pub skip:Vec<usize>,/// Without objects that float.
    pub no_floats:bool,/// For paper: objects in more detail than the units of the drawing.
    pub fine:bool,/// Number of the page, for boxes that show it.
    pub number:Option<usize>,/// Empty boxes say what belongs into them.
    pub hints:bool}
type Sprite=(std::sync::Arc<Style>,objects::Pixels);
/// Finished pictures of objects, and how many bytes they take.
thread_local!{static SPRITES:std::cell::RefCell<(HashMap<(usize,u32,u32),Sprite>,usize)>=std::cell::RefCell::default();}
const ROOM:usize=160<<20;
/// A box as it looks on this page: with its number, or with what belongs into it.
fn stand_in(o:&objects::Object,look:&Look)->Option<(objects::Object,u32)>{
    let number=look.number.filter(|_|o.tag.ph=="sldNum");let hint=look.hints&&!o.tag.hint.is_empty()&&o.shape().is_some_and(|s|s.text.text.trim().is_empty());if number.is_none()&&!hint{return None;}
    let mut o=o.clone();let s=o.shape_mut()?;if let Some(n)=number{if s.text.text.is_empty(){return None;}let l=s.text.looks().remove(0);s.text.spans.clear();s.text.paras.clear();s.text.text=n.to_string();s.text.size=l.size;s.text.color=l.color;s.text.font=l.font;return Some((o,n as u32+1));}
    s.line=objects::Line{on:true,color:0x9a9da6,width:3,dash:1,..objects::Line::default()};let t=o.tag.hint.clone();let s=o.shape_mut()?;s.text.text=t;s.text.spans.clear();s.text.paras.clear();s.text.color=0x8a8d96;Some((o,1))
}
fn cref(c:u32)->u32{(c&255)<<16|c&0xff00|c>>16&255}
unsafe fn fill(dc:HDC,r:RECT,c:u32){unsafe{let b=CreateSolidBrush(cref(c));FillRect(dc,&r,b);DeleteObject(b);}}
/// Space between lines belongs to the marked part as well, so that it is one area.
fn marked(p:&Page,m:&Range<usize>)->Vec<[f32;4]>{let mut v=vec![];for l in p.lines.iter().filter(|l|!l.again){let (a,b)=(l.para+l.row.units.start,l.para+l.row.units.end);let end=b==l.para+l.text.len();if m.start>=b+end as usize||m.end<=a{continue;}
    let mark=if end&&m.end>b{90.0}else{0.0};let mut any=false;for t in &l.row.bits{let (s,e)=((m.start.max(l.para)-l.para).max(t.units.start),(m.end-l.para).min(t.units.end));if s>=e{continue;}any=true;let (x,z)=if s==t.units.start&&e==t.units.end{(t.x,t.x+t.w)}else{let side=|u:usize|if u==t.units.end{let start=l.text.x_of(&l.row,t.units.start);if (start-t.x).abs()<0.5{t.x+t.w}else{t.x}}else{l.text.x_of(&l.row,u)};let (a,b)=(side(s),side(e));(a.min(b),a.max(b))};v.push([l.x+x,l.top,l.x+z,l.bottom]);}
    if mark>0.0{let x=l.x+if any||m.start<=a{l.row.bits.iter().map(|b|b.w).sum()}else{l.text.x_of(&l.row,m.start.max(l.para)-l.para)};v.push([x,l.top,x+mark,l.bottom]);}}v}
/// An object as pixels, kept until its look or the zoom changes. The corner is that of the unturned box.
unsafe fn object(dc:HDC,st:&std::sync::Arc<Style>,f:&mut Shaper,x:f32,y:f32,k:f32,look:&Look){unsafe{let Some(img)=&st.image else{return};if let Some(g)=crate::docx::preserve::nest::grid(img){crate::docx::preserve::nest::draw(dc,g,f,x,y,k,look);return;}if !objects::ready(){return;}let fine=look.fine;let q=if fine{220.0/1440.0}else{k};
    SPRITES.with(|c|{let (c,used)=&mut *c.borrow_mut();if *used>ROOM{c.clear();*used=0;}let own;let o=match &img.object{Some(o)=>&**o,None=>{own=objects::picture_object(img);&own}};let other=stand_in(o,look);let (o,extra)=other.as_ref().map_or((o,0),|v|(&v.0,v.1));let key=(std::sync::Arc::as_ptr(st) as usize,q.to_bits(),extra);
        let e=match c.entry(key){std::collections::hash_map::Entry::Occupied(e)=>e.into_mut(),std::collections::hash_map::Entry::Vacant(e)=>{let Some(mut p)=objects::pixels(o,q).ok() else{return};p.data=p.premultiplied();*used+=p.data.len();e.insert((st.clone(),p))}};
        let b=objects::bounds(o);let p=&e.1;let mem=CreateCompatibleDC(null_mut());let mut bi:BITMAPINFO=std::mem::zeroed();bi.bmiHeader=BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:p.w,biHeight:-p.h,biPlanes:1,biBitCount:32,..std::mem::zeroed()};let mut bits:*mut std::ffi::c_void=null_mut();let bmp=CreateDIBSection(mem,&bi,DIB_RGB_COLORS,&mut bits,null_mut(),0);if bmp.is_null(){DeleteDC(mem);return;}
        std::slice::from_raw_parts_mut(bits as *mut u8,p.data.len()).copy_from_slice(&p.data);let old=SelectObject(mem,bmp);let (w,h)=if fine{(((b.2-b.0)*k).round().max(1.0) as i32,((b.3-b.1)*k).round().max(1.0) as i32)}else{(p.w,p.h)};
        GdiAlphaBlend(dc,(x+b.0*k).round() as i32,(y+b.1*k).round() as i32,w,h,mem,0,0,p.w,p.h,BLENDFUNCTION{BlendOp:0,BlendFlags:0,SourceConstantAlpha:255,AlphaFormat:1});SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);});}}
#[allow(clippy::too_many_arguments)]pub unsafe fn page(dc:HDC,s:&Store,f:&mut Shaper,p:&Page,x:f32,y:f32,k:f32,look:&Look){unsafe{
    let px=|v:f32|v.round() as i32;let (ox,oy)=(x/k,y/k);
    // A slide brings its ground and everything its layout puts there.
    if let Some(l)=p.lines.first().and_then(|l|s.format(l.para+l.text.len()).slide.as_ref()){
        let c=match l.shown(){crate::pptx::Back::Color(c)=>c,_=>0xffffff};fill(dc,RECT{left:px(x),top:px(y),right:px(x+p.setup.width as f32*k),bottom:px(y+p.setup.height as f32*k)},c);
        for a in l.under.iter().chain(&l.art){let at=a.image.as_ref().and_then(|i|i.object.as_ref()).map_or((0,0),|o|(o.place.x,o.place.y));object(dc,a,f,x+at.0 as f32*k,y+at.1 as f32*k,k,look);}
    }
    for b in &p.boxes{if let Some(c)=b.look.fill{fill(dc,RECT{left:px(x+b.at[0]*k),top:px(y+b.at[1]*k),right:px(x+b.at[2]*k),bottom:px(y+b.at[3]*k)},c);}}
    let floats=|behind:bool,sh:&mut Shaper|{if look.no_floats{return;}let mut v:Vec<_>=p.floats.iter().filter(|f|(f.wrap==BEHIND)==behind&&!look.skip.contains(&f.at)).collect();v.sort_by_key(|f|s.look(f.at).image.as_ref().and_then(|i|i.object.as_ref()).map_or(0,|o|o.place.z));for f in v{object(dc,s.look(f.at),sh,x+f.place[0]*k,y+f.place[1]*k,k,look);}};
    floats(true,f);
    // Ground and lines of paragraphs; neighbours of one kind share them.
    let mut bands:Vec<(crate::docx::Band,[f32;4],usize)>=vec![];
    for l in &p.lines{let b=s.format(l.para+l.text.len()).band;if b==Default::default(){continue;}let (a,z)=l.span;match bands.last_mut(){Some(v) if v.0==b&&(v.1[0]-a).abs()<1.0&&(v.1[2]-z).abs()<1.0&&l.top>=v.1[1]-1.0&&(v.2==l.para||l.top-v.1[3]<900.0&&p.lines.iter().all(|q|q.top<v.1[3]-0.5||q.bottom>l.top+0.5||q.span!=l.span||s.format(q.para+q.text.len()).band==b))=>{v.1[3]=v.1[3].max(l.bottom);v.2=l.para;}_=>bands.push((b,[a,l.top,z,l.bottom],l.para))}}
    for (b,[a,t,z,e],_) in &bands{let pad=if b.edges!=0{80.0}else{0.0};let (a,z,t,e)=(px(x+(a-pad)*k),px(x+(z+pad)*k),px(y+(t-pad/4.0)*k),px(y+(e+pad/4.0)*k));if let Some(c)=b.fill{fill(dc,RECT{left:a,top:t,right:z,bottom:e},c);}
        let w=(b.width as f32*2.5*k).round().max(1.0) as i32;for (bit,r) in [(1,RECT{left:a,top:t,right:z,bottom:t+w}),(2,RECT{left:a,top:t,right:a+w,bottom:e}),(4,RECT{left:a,top:e-w,right:z,bottom:e}),(8,RECT{left:z-w,top:t,right:z,bottom:e})]{if b.edges&bit!=0{fill(dc,r,b.color);}}}
    if let Some(m)=&look.marked{for r in marked(p,m){fill(dc,RECT{left:px(x+r[0]*k),top:px(y+r[1]*k),right:px(x+r[2]*k).max(px(x+r[0]*k)+1),bottom:px(y+r[3]*k)},0xb5d3f7);}}
    let edge=(15.0*k).round().max(1.0) as i32;let mut runs:HashMap<(bool,i32),Vec<(i32,i32)>>=HashMap::new();
    for b in &p.boxes{let [l,t,r,e]=b.at;let (l,t,r,e)=(px(x+l*k),px(y+t*k),px(x+r*k),px(y+e*k));let n=b.look.edges;if n&1!=0&&b.look.down!=2{runs.entry((true,t)).or_default().push((l,r));}if n&2!=0{runs.entry((false,l)).or_default().push((t,e));}if n&4!=0&&b.look.down==0{runs.entry((true,e)).or_default().push((l,r));}if n&8!=0{runs.entry((false,r)).or_default().push((t,e));}}
    // A merged cell ends where the last of its parts does.
    for b in p.boxes.iter().filter(|b|b.look.down>0&&b.look.edges&4!=0){if !p.boxes.iter().any(|q|q.look.down==2&&(q.at[0]-b.at[0]).abs()<60.0&&(q.at[1]-b.at[3]).abs()<2.0){runs.entry((true,px(y+b.at[3]*k))).or_default().push((px(x+b.at[0]*k),px(x+b.at[2]*k)));}}
    for ((flat,at),v) in runs{for (a,b) in v{fill(dc,if flat{RECT{left:a,top:at,right:b+edge,bottom:at+edge}}else{RECT{left:at,top:a,right:at+edge,bottom:b+edge}},0x000000);}}
    let tick=|c:u32|c;
    // Fields are shaded on screen, not on paper.
    if !look.fine&&s.has_fields(){for l in &p.lines{let (a,b)=(l.para+l.row.units.start,l.para+l.row.units.end);let mut i=a;while i<b{let on=s.look(i).field.is_some();let mut e=i+1;while e<b&&s.look(e).field.is_some()==on{e+=1;}if on&&look.marked.as_ref().is_none_or(|m|m.end<=i||m.start>=e){let (u,v)=(l.text.x_of(&l.row,i-l.para),l.text.x_of(&l.row,e-l.para));fill(dc,RECT{left:px(x+(l.x+u.min(v))*k)-1,top:px(y+l.top*k),right:px(x+(l.x+u.max(v))*k)+1,bottom:px(y+l.bottom*k)},0xe6e9ef);}i=e;}}}
    for l in &p.lines{
        f.draw(dc,&l.text,&l.row,ox+l.x,oy+l.base,k,&tick);
        if let Some(v)=&l.label{let end=l.para+l.text.len();let mut small=Store::default();small.insert(0,&v.text.encode_utf16().collect::<Vec<_>>(),crate::text_pages::label_look(s,&(l.para..end)));let shaped=f.shape(&small,0..small.len());if let Some(r)=shaped.fill(0,1e6,0.0,true,&Default::default()){let left=l.span.0-s.format(end).indent().1.min(0) as f32-s.format(end).indent().0 as f32;f.draw(dc,&shaped,&r,ox+left+v.x,oy+l.base,k,&tick);}}
        for b in &l.row.bits{let i=&l.text.items[b.item];let at=l.para+b.units.start;if i.object&&b.w>0.0&&!look.skip.contains(&at){object(dc,&i.style,f,x+(l.x+b.x)*k,y+(l.base-i.up)*k,k,look);}}
    }
    floats(false,f);
}}
/// A page as pixels on white.
pub fn picture(s:&Store,f:&mut Shaper,p:&Page,k:f32,look:&Look)->(i32,i32,Vec<u8>){unsafe{let (w,h)=((p.setup.width as f32*k) as i32,(p.setup.height as f32*k) as i32);let mut bi:BITMAPINFO=std::mem::zeroed();bi.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;bi.bmiHeader.biWidth=w;bi.bmiHeader.biHeight=-h;bi.bmiHeader.biPlanes=1;bi.bmiHeader.biBitCount=32;
    let dc=CreateCompatibleDC(null_mut());let mut bits:*mut std::ffi::c_void=null_mut();let b=CreateDIBSection(dc,&bi,DIB_RGB_COLORS,&mut bits,null_mut(),0);let old=SelectObject(dc,b);fill(dc,RECT{left:0,top:0,right:w,bottom:h},0xffffff);page(dc,s,f,p,0.0,0.0,k,look);GdiFlush();let v=std::slice::from_raw_parts(bits as *const u8,(w*h*4) as usize).to_vec();SelectObject(dc,old);DeleteObject(b);DeleteDC(dc);(w,h,v)}}
#[cfg(test)]mod tests{use super::*;use crate::{docx::*,objects::*,text_lines::Shaper,text_pages::*,text_store::*};use std::ffi::c_void;
/// A page as a picture.
fn save(name:&str,(w,h,mut v):(i32,i32,Vec<u8>)){if let Some(d)=std::env::var_os("OFFICE_PAGES"){for p in v.chunks_exact_mut(4){p[3]=255;}let p=Pixels{w,h,data:v};std::fs::write(std::path::Path::new(&d).join(name),p.png(false).unwrap()).unwrap();}}
pub fn sample()->Store{let long="The quarterly report describes how the new office behaves when long paragraphs are divided into lines, and which words have to move to the next one. ";
    let mut d=Document::from_text(&format!("A page from the new engine\n{0}{0}{0}\nதமிழ் மொழி and العربية في السطر with 😀 and 日本語 in one line.\nFirst point\nSecond point, which is long enough to need a second line so that the hanging indent can be seen clearly here\nFirst number\nSecond number\n{0}{0}\nAfter the table. {0}{0}{0}",long));
    d.paragraphs[0].runs[0].style=Style{size:40,bold:true,color:0x1f4e9e,..Style::default()};d.paragraphs[0].spacing.after=160;d.paragraphs[1].align=Align::Justify;for i in [3,4]{d.paragraphs[i].list=ListKind::Bullet;}for i in [5,6]{d.paragraphs[i].list=ListKind::Decimal;}for i in [1,2,4,6,7,8]{d.paragraphs[i].spacing.after=140;}
    let r=&mut d.paragraphs[7].runs;let mut b=r[0].clone();b.text="Bold, ".into();b.style.bold=true;let mut u=b.clone();u.text="underlined ".into();u.style.underline=true;u.style.bold=false;let mut m=b.clone();m.text="and marked".into();m.style.background=Some(0xffff00);m.style.bold=false;let mut e=b.clone();e.text="2".into();e.style.script=Script::Super;let mut z=b.clone();z.text=". ".into();z.style.bold=false;r.splice(0..0,[b,u,m,e,z]);
    let mut o=Object::new(3000,2000,Kind::Shape(Shape::named("star5")));o.place=Place{wrap:AROUND,x:3000,y:200,hrel:2,vrel:2,..Place::default()};d.paragraphs[8].runs.insert(0,Run{text:"\u{fffc}".into(),style:Style{image:Some(crate::docx::pictures::Image{png:vec![],width:3000,height:2000,object:Some(o.into())}),..Style::default()}});
    let mut t=Table::blank(8,5,3,9000);for (i,r) in t.rows.iter_mut().enumerate(){for (k,c) in r.cells.iter_mut().enumerate(){c.paragraphs=Document::from_text(&format!("Row {} cell {}",i+1,k+1)).paragraphs;if i==0{c.look.fill=Some(0xdce6f5);c.paragraphs[0].runs[0].style.bold=true;}if k==2{c.paragraphs[0].align=Align::Right;}}}t.rows[1].cells[0].look.down=1;t.rows[2].cells[0].look.down=2;t.rows[2].cells[0].paragraphs=vec![Paragraph::default()];t.rows[3].cells[1].paragraphs=Document::from_text(long).paragraphs;t.rows[3].cells[0].look.valign=1;t.rows[3].cells[2].look.valign=2;d.tables.push(t);Store::load(&d)}
#[test]fn a_page_shows_everything(){let s=sample();if let Some(d)=std::env::var_os("OFFICE_PAGES"){std::fs::write(std::path::Path::new(&d).join("sample.docx"),encode_docx(&s.document()).unwrap()).unwrap();}let mut f=Shaper::default();let p=layout(&s,&[Section{end:usize::MAX,setup:PageSetup::default(),..Default::default()}],&mut f,&mut Cache::default());let from=s.len()-300;for (i,q) in p.pages.iter().enumerate(){let v=picture(&s,&mut f,q,0.1,&Look{marked:Some(from..from+90),..Look::default()});
    let ink=v.2.chunks_exact(4).filter(|p|p[0]<128&&p[1]<128&&p[2]<128).count();assert!(ink>200||i>0,"{ink}");save(&format!("page{i}.png"),v);}
    let mut blue=|m:Option<Range<usize>>|{let v=picture(&s,&mut f,&p.pages[0],0.05,&Look{marked:m,..Look::default()});v.2.chunks_exact(4).filter(|p|p[..3]==[0xf7,0xd3,0xb5]).count()};assert_eq!(blue(None),0);assert!(blue(Some(0..60))>100);}
}

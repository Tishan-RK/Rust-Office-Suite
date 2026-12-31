//! Words inside text boxes and shapes: every stretch can have its own look, every
//! paragraph its own alignment. Lines are laid out here so that a box can grow with its text.
use std::{ptr::null_mut,result::Result::Ok};
use windows_sys::Win32::Graphics::GdiPlus::*;
use crate::{objects::{self,Kind,Object,Pixels,Span,Text},shapes};
/// A paragraph that starts like this is a list entry with hanging lines.
pub const BULLET:&str="\u{2022}\t";
const TAB:f32=720.0;pub const HANG:f32=360.0;
/// Space between the edge of a shape and its text, in twips.
pub const INSET:(f32,f32)=(144.0,72.0);
impl Text{
    fn whole(&self)->Span{Span{len:self.text.chars().count(),font:self.font.clone(),size:self.size,color:self.color,bold:self.bold,italic:self.italic,underline:false,strike:false}}
    /// The looks from start to end. Always covers the text exactly.
    pub fn looks(&self)->Vec<Span>{if !self.spans.is_empty()&&self.spans.iter().map(|s|s.len).sum::<usize>()==self.text.chars().count(){self.spans.clone()}else{vec![self.whole()]}}
    pub fn set_looks(&mut self,list:Vec<Span>){
        let mut v:Vec<Span>=vec![];for s in list.into_iter().filter(|s|s.len>0){match v.last_mut(){Some(l) if (Span{len:s.len,..l.clone()})==s=>l.len+=s.len,_=>v.push(s)}}
        if let Some(f)=v.first(){self.font=f.font.clone();self.size=f.size;self.color=f.color;self.bold=f.bold;self.italic=f.italic;}
        if v.len()==1&&!v[0].underline&&!v[0].strike{v.clear();}self.spans=v;
    }
    /// Change the look of all words.
    pub fn restyle(&mut self,f:impl Fn(&mut Span)){let mut v=self.looks();let empty=self.text.is_empty();for s in &mut v{f(s);}if empty{let s=&v[0];self.font=s.font.clone();self.size=s.size;self.color=s.color;self.bold=s.bold;self.italic=s.italic;}self.set_looks(v);}
    pub fn align_of(&self,line:usize)->u8{self.paras.get(line).copied().unwrap_or(self.align)}
    pub fn set_aligns(&mut self,v:Vec<u8>){if let Some(a)=v.first(){self.align=*a;}self.paras=if v.iter().all(|a|*a==v[0]){vec![]}else{v};}
    /// Whether the simple drawing of one look in one block is not enough.
    pub fn rich(&self)->bool{self.grow||self.vertical||self.align>2||!self.spans.is_empty()||!self.paras.is_empty()||self.text.contains(['\t','\u{b}'])||self.lead>0||self.gap>0||self.pad.is_some()||self.nowrap}
    /// Space between the edges and the words: left, top, right, bottom.
    pub fn edges(&self)->(f32,f32,f32,f32){self.pad.map_or((INSET.0,INSET.1,INSET.0,INSET.1),|p|(p[0] as f32,p[1] as f32,p[2] as f32,p[3] as f32))}
}
/// Level of a list entry from 0, and how many letters its mark takes with the tab behind it.
/// Entries of deeper levels begin with that many tabs.
pub fn entry(p:&str)->Option<(usize,usize)>{
    let rest=p.trim_start_matches('\t');let level=p.len()-rest.len();let mut c=rest.chars();let first=c.next()?;
    if !first.is_alphanumeric()&&!first.is_whitespace()&&c.next()==Some('\t'){return Some((level.min(8),2));}
    let n=rest.chars().take_while(|c|c.is_ascii_digit()).count();((1..4).contains(&n)&&rest[n..].starts_with(".\t")).then_some((level.min(8),n+2))
}
struct Face{font:*mut GpFont,family:*mut GpFontFamily,up:f32,line:f32}
impl Drop for Face{fn drop(&mut self){unsafe{GdipDeleteFont(self.font);GdipDeleteFontFamily(self.family);}}}
unsafe fn face(s:&Span,k:f32)->Option<Face>{unsafe{
    let family=objects::typeface(&s.font);let style=s.bold as i32|(s.italic as i32)<<1|(s.underline as i32)<<2|(s.strike as i32)<<3;let size=(s.size as f32*10.0*k).max(1.0);let mut font=null_mut();
    if GdipCreateFont(family,size,style,UnitWorld,&mut font)!=0{GdipDeleteFontFamily(family);return None;}let (mut em,mut up,mut line)=(0u16,0u16,0u16);GdipGetEmHeight(family,style&3,&mut em);GdipGetCellAscent(family,style&3,&mut up);GdipGetLineSpacing(family,style&3,&mut line);let em=em.max(1) as f32;Some(Face{font,family,up:up as f32*size/em,line:line as f32*size/em})
}}
struct Format(*mut GpStringFormat);impl Drop for Format{fn drop(&mut self){unsafe{GdipDeleteStringFormat(self.0);}}}
unsafe fn format()->Format{unsafe{let (mut base,mut f)=(null_mut(),null_mut());GdipStringFormatGetGenericTypographic(&mut base);GdipCloneStringFormat(base,&mut f);let mut flags=0;GdipGetStringFormatFlags(f,&mut flags);GdipSetStringFormatFlags(f,flags|0x800|0x1000);Format(f)}}
/// Some letters at a place, in twips from the top left of the text.
struct Bit{x:f32,y:f32,w:f32,text:String,look:usize}
/// All lines for a width, with the height they need.
unsafe fn lay(g:*mut GpGraphics,t:&Text,looks:&[Span],width:f32)->(Vec<Bit>,f32){unsafe{
    let limit=if t.nowrap{1e7}else{width};let plain=looks.len();let looks=&with_eastern(t,looks)[..];
    let faces:Vec<Option<Face>>=looks.iter().map(|s|face(s,1.0)).collect();let form=format();let mut known:std::collections::HashMap<(usize,String),f32>=Default::default();
    let mut wide=|look:usize,s:&str|->f32{if let Some(w)=known.get(&(look,s.to_owned())){return *w;}let Some(f)=&faces[look] else{return 0.0};let w=objects::wide(s);let q=RectF{X:0.0,Y:0.0,Width:1e6,Height:1e6};let mut b:RectF=std::mem::zeroed();GdipMeasureString(g,w.as_ptr(),-1,f.font,&q,form.0,&mut b,null_mut(),null_mut());known.insert((look,s.to_owned()),b.Width);b.Width};
    let mut each=looks.iter().enumerate().take(plain).flat_map(|(i,s)|std::iter::repeat_n(i,s.len));let mut out:Vec<Bit>=vec![];let mut y=0.0f32;let mut last=0usize;
    for (n,para) in t.text.split('\n').enumerate(){
        let letters:Vec<(char,usize)>=para.chars().map(|c|(c,each.next().unwrap_or(0)+if eastern(c){plain}else{0})).collect();let hang=entry(para).map_or(0.0,|e|HANG*(e.0+1) as f32);if n>0{y+=t.gap as f32;}let first=letters.first().map_or(last,|l|l.1);
        // Words, gaps and tabs, each in one look.
        let mut parts:Vec<(String,usize,u8)>=vec![];for (c,l) in &letters{let kind=match c{'\t'=>2,' '=>1,'\u{b}'=>3,_=>0u8};match parts.last_mut(){Some(p) if p.1==*l&&p.2==kind&&kind<2=>p.0.push(*c),_=>parts.push((c.to_string(),*l,kind))}last=*l;}
        let right=para.chars().find(|c|rtl(*c)||ltr(*c)).is_some_and(rtl);let align=t.align_of(n);let mut line:Vec<(Bit,u8)>=vec![];let mut x=0.0f32;
        let mut flush=|line:&mut Vec<(Bit,u8)>,x:&mut f32,end:bool,left:f32|{
            let used:Vec<usize>=if line.is_empty(){vec![first]}else{line.iter().map(|b|b.0.look).collect()};let up=used.iter().filter_map(|i|faces[*i].as_ref()).map(|f|f.up).fold(0.0,f32::max);let down=used.iter().filter_map(|i|faces[*i].as_ref()).map(|f|f.line-f.up).fold(0.0,f32::max);
            while line.last().is_some_and(|b|b.1==1){line.pop();}let full=line.last().map_or(0.0,|b|b.0.x+b.0.w);let free=if t.nowrap{width-full}else{(width-full).max(0.0)};seen_order(line,right);let gaps=line.iter().filter(|b|b.1==1).count();let (mut shift,step)=match align{1=>(free/2.0,0.0),2=>(free,0.0),3 if !end&&gaps>0=>(0.0,free/gaps as f32),_=>(0.0,0.0)};
            for (mut b,kind) in line.drain(..){b.x+=shift;b.y=y+up-faces[b.look].as_ref().map_or(0.0,|f|f.up);if kind==1{shift+=step;}if kind!=2{out.push(b);}}y+=(up+down)*if t.lead>0{t.lead as f32/100.0}else{1.0};*x=left;
        };
        let mut i=0;while i<parts.len(){
            let (s,l,kind)=parts[i].clone();if kind==1{let w=wide(l,&s);line.push((Bit{x,y:0.0,w,text:s,look:l},1));x+=w;i+=1;continue;}
            if kind==3{flush(&mut line,&mut x,true,hang);i+=1;continue;}
            if kind==2{let to=if hang>0.0&&x<hang-0.5{(((x/HANG).floor()+1.0)*HANG).min(hang)}else{((x/TAB).floor()+1.0)*TAB};line.push((Bit{x,y:0.0,w:to-x,text:String::new(),look:l},2));x=to;i+=1;continue;}
            // A word can change its look half way.
            let mut j=i;let mut need=0.0;while j<parts.len()&&parts[j].2==0{need+=wide(parts[j].1,&parts[j].0);j+=1;}
            if x+need>limit+1.0&&line.iter().any(|b|b.1==0){flush(&mut line,&mut x,false,hang);}
            for (s,l,_) in &parts[i..j]{let mut rest:&str=s;while !rest.is_empty(){let w=wide(*l,rest);if x+w<=limit+1.0||need<=limit-x+1.0{line.push((Bit{x,y:0.0,w,text:rest.to_owned(),look:*l},0));x+=w;break;}
                // Too long for any line: as many letters as fit, at least one.
                let mut cut=0;for (at,c) in rest.char_indices(){let to=at+c.len_utf8();if at>0&&x+wide(*l,&rest[..to])>width{break;}cut=to;}let w=wide(*l,&rest[..cut]);line.push((Bit{x,y:0.0,w,text:rest[..cut].to_owned(),look:*l},0));x+=w;rest=&rest[cut..];if !rest.is_empty(){flush(&mut line,&mut x,false,hang);}}}
            i=j;
        }
        flush(&mut line,&mut x,true,0.0);each.next();
    }
    (out,y)
}}
fn laid(t:&Text,looks:&[Span],width:f32)->(Vec<Bit>,f32){let mut r=(vec![],0.0);if let Ok(mut p)=Pixels::new(4,4){let _=unsafe{p.draw(|g|r=lay(g,t,looks,width))};}r}
/// Height of the lines in twips.
pub fn height(t:&Text,width:f32)->f32{laid(t,&t.looks(),width.max(60.0)).1}
/// The least height of a shape that shows all of its text.
pub fn needed(o:&Object)->i32{let Kind::Shape(s)=&o.kind else{return o.h};let f=shapes::text_box(&s.preset);let i=s.text.edges();let w=o.w as f32*(f.2-f.0)-i.0-i.2;((height(&s.text,w)+i.1+i.3)/(f.3-f.1).max(0.1)).ceil() as i32}
/// How far words stick out of their shape: at the top, the bottom, the left and the right.
pub fn spill(s:&crate::objects::Shape,w:f32,h:f32)->[f32;4]{
    let t=&s.text;if t.lead==0&&!t.nowrap||t.vertical||t.text.trim().is_empty(){return [0.0;4];}let f=shapes::text_box(&s.preset);let i=t.edges();let (w,h)=((w*(f.2-f.0)-i.0-i.2).max(60.0),(h*(f.3-f.1)-i.1-i.3).max(60.0));
    if t.nowrap{let (bits,tall)=laid(t,&t.looks(),w);let l=bits.iter().map(|b|b.x).fold(0.0,f32::min);let r=bits.iter().map(|b|b.x+b.w).fold(w,f32::max);let over=(tall-h).max(0.0);let v=match t.valign{1=>(over/2.0,over/2.0),2=>(over,0.0),_=>(0.0,over)};return [v.0,v.1,-l,r-w];}
    // Most words fit by far; only close cases are measured.
    let size=t.spans.iter().map(|s|s.size).max().unwrap_or(t.size) as f32*10.0;let rows:f32=t.text.split(['\n','\u{b}']).map(|l|(l.chars().count() as f32*size*0.9/w).ceil().max(1.0)).sum();if rows*(size*1.5*t.lead as f32/100.0+t.gap as f32)<h{return [0.0;4];}
    let over=(height(t,w)-h).max(0.0);match t.valign{1=>[over/2.0,over/2.0,0.0,0.0],2=>[over,0.0,0.0,0.0],_=>[0.0,over,0.0,0.0]}
}
/// Chinese, Japanese and Korean letters.
fn eastern(c:char)->bool{matches!(c as u32,0x1100..=0x11ff|0x2e80..=0x9fff|0xac00..=0xd7af|0xf900..=0xfaff|0xff00..=0xffef|0x20000..=0x3ffff)}
/// The looks, then the same looks once more with a font that has all eastern letters.
fn with_eastern(t:&Text,looks:&[Span])->Vec<Span>{
    let mut v=looks.to_vec();if !t.text.chars().any(eastern){return v;}let any=|a:u32,b:u32|t.text.chars().any(|c|(a..=b).contains(&(c as u32)));let font=if any(0x3040,0x30ff){"Yu Gothic UI"}else if any(0xac00,0xd7af){"Malgun Gothic"}else{"Microsoft YaHei"};
    v.extend(looks.iter().map(|s|{let own=["YaHei","SimSun","SimHei","KaiTi","FangSong","DengXian","JhengHei","MingLiU","Yu ","Meiryo","MS Gothic","MS PGothic","MS Mincho","Malgun","Batang","Gulim"].iter().any(|n|s.font.contains(n));Span{font:if own{s.font.clone()}else{font.into()},..s.clone()}}));v
}
fn rtl(c:char)->bool{matches!(c as u32,0x590..=0x65f|0x66d..=0x6ef|0x6fa..=0x8ff|0xfb1d..=0xfdff|0xfe70..=0xfeff)}
fn ltr(c:char)->bool{c.is_alphabetic()&&!rtl(c)}
/// Put the words of one line into the order in which they are seen; words of Arabic and Hebrew run from the right.
fn seen_order(line:&mut [(Bit,u8)],right:bool){
    // Tabs divide a line into parts that stay where they are.
    for part in line.split_mut(|b|b.1==2){
        if part.len()<2||!right&&!part.iter().any(|b|b.0.text.chars().any(rtl)){continue;}let base=right as u8;
        // The side a word belongs to, and how deep it is nested; numbers follow the words before them.
        let mut last=right;let known:Vec<Option<(bool,u8)>>=part.iter().map(|b|{let t=&b.0.text;if t.chars().any(rtl){last=true;Some((true,1))}else if t.chars().any(ltr){last=false;Some((false,base*2))}else if t.chars().any(char::is_numeric){Some((last,if last{2}else{base*2}))}else{None}}).collect();
        let mut level=vec![];let mut before=right;for i in 0..known.len(){level.push(match known[i]{Some((side,l))=>{before=side;l},None=>{let after=known[i+1..].iter().flatten().next().map_or(right,|k|k.0);if before!=after{base}else if before{1}else{base*2}}});}
        let mut order:Vec<usize>=(0..part.len()).collect();
        for l in (1..=2u8).rev(){let mut i=0;while i<order.len(){if level[order[i]]>=l{let mut j=i;while j<order.len()&&level[order[j]]>=l{j+=1;}order[i..j].reverse();i=j;}else{i+=1;}}}
        let mut x=part[0].0.x;for i in order{part[i].0.x=x;x+=part[i].0.w;}
    }
}
/// Draw into a box given in twips, `k` pixels for each twip.
pub unsafe fn draw(g:*mut GpGraphics,t:&Text,r:(f32,f32,f32,f32),k:f32){unsafe{
    let mut st=0;GdipSaveGraphics(g,&mut st);let (w,h)=if t.vertical{GdipTranslateWorldTransform(g,(r.0+r.2)*k,r.1*k,MatrixOrderPrepend);GdipRotateWorldTransform(g,90.0,MatrixOrderPrepend);(r.3,r.2)}else{GdipTranslateWorldTransform(g,r.0*k,r.1*k,MatrixOrderPrepend);(r.2,r.3)};
    let looks=t.looks();let (bits,tall)=laid(t,&looks,w);let off=match t.valign{1=>(h-tall)/2.0,2=>h-tall,_=>0.0};let off=if t.lead>0{off}else{off.max(0.0)};let form=format();let faces:Vec<_>=with_eastern(t,&looks).iter().map(|s|(face(s,k),objects::solid(objects::argb(s.color,0)))).collect();
    for b in bits{let (Some(f),brush)=&faces[b.look] else{continue};let w=objects::wide(&b.text);let q=RectF{X:b.x*k,Y:(b.y+off)*k,Width:0.0,Height:0.0};GdipDrawString(g,w.as_ptr(),-1,f.font,&q,form.0,brush.0);}
    GdipRestoreGraphics(g,st);
}}
#[cfg(test)]mod tests{use super::*;
    fn span(n:usize,bold:bool)->Span{Span{len:n,bold,..Text::default().whole()}}
    #[test]fn looks_cover_the_text_and_join_again(){
        let mut t=Text{text:"One two".into(),..Text::default()};t.set_looks(vec![span(3,true),span(2,false),span(2,false)]);assert_eq!(t.spans.len(),2);assert!(t.bold&&t.rich());t.restyle(|s|s.bold=false);assert!(t.spans.is_empty()&&!t.rich());
        t.restyle(|s|s.underline=true);assert!(t.looks()[0].underline);t.text.push('!');assert_eq!(t.looks(),vec![t.whole()],"looks that no longer fit are left out");
        t.set_aligns(vec![1,1]);assert!(t.paras.is_empty()&&t.align==1);t.set_aligns(vec![0,2]);assert_eq!((t.align_of(1),t.align_of(5)),(2,0));
    }
    #[test]fn arabic_words_run_from_the_right_and_lines_may_stay_whole(){
        let mut t=Text{text:"\u{645}\u{631} 12 abc def \u{628}\u{627}".into(),align:0,lead:100,..Text::default()};let v=laid(&t,&t.looks(),20000.0).0;let at=|s:&str|v.iter().find(|b|b.text==s).unwrap().x;
        assert!(at("\u{645}\u{631}")>at("12")&&at("12")>at("def"),"numbers and words stand to the left of the first word");assert!(at("abc")<at("def")&&at("\u{628}\u{627}")<at("abc"),"foreign words keep their own order");
        t.text="abc \u{645}\u{631} \u{628}\u{627} end".into();let v=laid(&t,&t.looks(),20000.0).0;let at=|s:&str|v.iter().find(|b|b.text==s).unwrap().x;assert!(at("abc")<at("\u{628}\u{627}")&&at("\u{628}\u{627}")<at("\u{645}\u{631}")&&at("\u{645}\u{631}")<at("end"));
        let mut t=Text{text:"many words in one line".into(),align:1,nowrap:true,..Text::default()};let (v,tall)=laid(&t,&t.looks(),500.0);let one=v.iter().all(|b|(b.y-v[0].y).abs()<0.5);assert!(one&&v[0].x<0.0&&tall<600.0);t.nowrap=false;assert!(laid(&t,&t.looks(),500.0).1>tall*2.0);
    }
    #[test]fn lines_wrap_grow_and_stay_inside(){
        let words="A box that grows with every line that is written into it ".repeat(4);let mut t=Text{text:words.clone(),grow:true,..Text::default()};let one=height(&Text{text:"A".into(),..t.clone()},4000.0);let (wide,narrow)=(height(&t,8000.0),height(&t,2000.0));assert!(wide>one*1.5&&narrow>wide*2.5,"{one} {wide} {narrow}");
        for align in 0..4{t.align=align;let (b,_)=laid(&t,&t.looks(),2000.0);assert!(b.iter().all(|b|b.x>=-1.0&&b.x+b.w<=2002.0));assert_eq!(b.iter().map(|b|b.text.trim()).collect::<String>(),words.replace(' ',""));}
        t.text="Unbreakablewordthatislongerthanitsbox".into();let (b,_)=laid(&t,&t.looks(),1200.0);assert!(b.len()>1&&b.iter().all(|b|b.x+b.w<=1202.0));
        t.text=format!("{BULLET}{words}");t.align=0;let (b,_)=laid(&t,&t.looks(),3000.0);let top=b[0].y;assert!(b.iter().filter(|b|b.y>top+10.0).all(|b|b.x>=HANG-1.0),"further lines of an entry hang");
        t.text="a\n\nb".into();let h=height(&t,3000.0);assert!((h-3.0*one).abs()<3.0,"empty lines count");
    }
}

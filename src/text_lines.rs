//! Shaping and lines. Letters are measured at the size of the font's own grid, so a line
//! ends at the same word at every zoom, on paper and in a PDF. All lengths are twips.
use crate::{docx::{self,Script,Style},text_store::{LINE,OBJECT,PAGE,Store}};
use std::{collections::HashMap,ffi::c_void,ops::Range,ptr::{null,null_mut},rc::Rc,sync::Arc};
use windows_sys::Win32::{Foundation::*,Globalization::*,Graphics::Gdi::*};
const EM:i32=2048;pub const TAB_STOP:f32=720.0;
/// Where tabs end in a paragraph. Places count from the edge of its column.
#[derive(Clone,Copy,Default)]pub struct Stops<'a>{pub tabs:&'a [docx::Tab],/// The indent of a hanging paragraph is a stop as well.
    pub hang:f32,/// Right edge of the text.
    pub edge:f32}
/// Fonts asked for letters that the chosen one does not have.
const SPARE:[&str;9]=["Segoe UI","Nirmala UI","Segoe UI Symbol","Segoe UI Emoji","Microsoft YaHei","Yu Gothic","Malgun Gothic","Leelawadee UI","Ebrima"];
type Key=(String,bool,bool);
struct Face{font:HFONT,cache:*mut c_void,up:f32,down:f32}
impl Drop for Face{fn drop(&mut self){unsafe{ScriptFreeCache(&mut self.cache);DeleteObject(self.font);}}}
/// One glyph of a line; `letter` counts characters.
#[derive(Clone,Copy,Debug)]pub struct Drawn{pub face:usize,pub id:u16,pub x:f32,pub y:f32,pub adv:f32,pub letter:usize}
struct Sharp{font:HFONT,cache:*mut c_void}
impl Drop for Sharp{fn drop(&mut self){unsafe{ScriptFreeCache(&mut self.cache);DeleteObject(self.font);}}}
unsafe fn make(key:&Key,height:i32,under:bool,strike:bool)->HFONT{unsafe{let mut l:LOGFONTW=std::mem::zeroed();l.lfHeight=-height;l.lfWeight=if key.1{700}else{400};l.lfItalic=key.2 as u8;l.lfUnderline=under as u8;l.lfStrikeOut=strike as u8;l.lfCharSet=DEFAULT_CHARSET as u8;l.lfOutPrecision=OUT_TT_PRECIS as u8;l.lfQuality=CLEARTYPE_QUALITY as u8;for (d,u) in l.lfFaceName.iter_mut().zip(key.0.encode_utf16().take(31)){*d=u;}CreateFontIndirectW(&l)}}
/// Letters of one look and one direction, or one object, tab or break.
#[derive(Clone)]pub struct Item{pub units:Range<usize>,pub style:Arc<Style>,face:usize,a:SCRIPT_ANALYSIS,glyphs:Vec<u16>,/// In twips.
    adv:Vec<f32>,off:Vec<(f32,f32)>,clust:Vec<u16>,vis:Vec<SCRIPT_VISATTR>,pub size:f32,pub up:f32,pub down:f32,/// Baseline above the line's own.
    raise:f32,level:u8,pub object:bool}
/// A paragraph ready to be put into lines. Places count from its first unit.
#[derive(Clone)]pub struct Shaped{pub units:Rc<Vec<u16>>,pub items:Vec<Item>,/// Width of the cluster that begins here.
    wide:Vec<f32>,/// 1: a line may begin here, 2: a space, 4: the cursor can stand here.
    marks:Vec<u8>,/// Height of an empty line.
    pub up:f32,pub down:f32}
#[derive(Clone,Debug)]pub struct Bit{pub item:usize,pub units:Range<usize>,pub x:f32,pub w:f32,/// What fills a tab.
    pub lead:u8}
#[derive(Clone,Debug,Default)]pub struct Row{pub units:Range<usize>,/// Without the spaces at the end.
    pub w:f32,pub bits:Vec<Bit>,pub up:f32,pub down:f32,/// Added to each space of a justified line.
    pub gap:f32}
/// Fonts by number. Shaped text belongs to the shaper that made it.
pub struct Shaper{dc:HDC,faces:Vec<Face>,names:HashMap<Key,usize>,keys:Vec<Key>,sharp:HashMap<(usize,i32,bool,bool),Sharp>,spare:HashMap<(usize,u32),usize>}
impl Drop for Shaper{fn drop(&mut self){self.faces.clear();self.sharp.clear();unsafe{DeleteDC(self.dc);}}}
impl Default for Shaper{fn default()->Self{Self{dc:unsafe{CreateCompatibleDC(null_mut())},faces:vec![],names:HashMap::new(),keys:vec![],sharp:HashMap::new(),spare:HashMap::new()}}}
struct Shape{glyphs:Vec<u16>,adv:Vec<i32>,off:Vec<GOFFSET>,clust:Vec<u16>,vis:Vec<SCRIPT_VISATTR>,a:SCRIPT_ANALYSIS,missing:bool}
impl Shaper{
    fn face(&mut self,name:&str,bold:bool,italic:bool)->usize{let key=(name.to_owned(),bold,italic);if let Some(i)=self.names.get(&key){return *i;}
        unsafe{let font=make(&key,EM,false,false);let old=SelectObject(self.dc,font);let mut m:TEXTMETRICW=std::mem::zeroed();GetTextMetricsW(self.dc,&mut m);SelectObject(self.dc,old);let e=EM as f32;self.faces.push(Face{font,cache:null_mut(),up:m.tmAscent as f32/e,down:(m.tmDescent+m.tmExternalLeading) as f32/e});}
        let i=self.faces.len()-1;self.keys.push(key.clone());self.names.insert(key,i);i}
    unsafe fn try_shape(&mut self,face:usize,text:&[u16],a:SCRIPT_ANALYSIS)->Option<Shape>{unsafe{
        let mut a=a;let f=&mut self.faces[face];let old=SelectObject(self.dc,f.font);let mut max=text.len()*3/2+16;let mut r;let (mut glyphs,mut clust,mut vis);let mut n=0;
        loop{glyphs=vec![0u16;max];clust=vec![0u16;text.len()];vis=vec![std::mem::zeroed::<SCRIPT_VISATTR>();max];r=ScriptShape(self.dc,&mut f.cache,text.as_ptr(),text.len() as i32,max as i32,&mut a,glyphs.as_mut_ptr(),clust.as_mut_ptr(),vis.as_mut_ptr(),&mut n);if r==0x8007000Eu32 as i32&&max<text.len()*16+64{max*=2;}else{break;}}
        if r==0x80040200u32 as i32{// This font has no rules for the script.
            SelectObject(self.dc,old);return None;}
        if r!=0{SelectObject(self.dc,old);return None;}let n=n as usize;glyphs.truncate(n);vis.truncate(n);let mut adv=vec![0i32;n];let mut off=vec![GOFFSET{du:0,dv:0};n];let mut abc:ABC=std::mem::zeroed();
        ScriptPlace(self.dc,&mut f.cache,glyphs.as_ptr(),n as i32,vis.as_ptr(),&mut a,adv.as_mut_ptr(),off.as_mut_ptr(),&mut abc);
        let mut p:SCRIPT_FONTPROPERTIES=std::mem::zeroed();p.cBytes=std::mem::size_of::<SCRIPT_FONTPROPERTIES>() as i32;ScriptGetFontProperties(self.dc,&mut f.cache,&mut p);SelectObject(self.dc,old);
        let missing=text.iter().enumerate().any(|(i,u)|*u>32&&!(0x200b..=0x200f).contains(u)&&!(0xfe00..=0xfe0f).contains(u)&&!(0x202a..=0x202e).contains(u)&&glyphs.get(clust[i] as usize).is_some_and(|g|*g==p.wgDefault||*g==p.wgInvalid&&p.wgInvalid!=p.wgBlank));Some(Shape{glyphs,adv,off,clust,vis,a,missing})
    }}
    unsafe fn best(&mut self,name:&str,style:&Style,text:&[u16],a:SCRIPT_ANALYSIS)->(usize,Shape){unsafe{
        let main=self.face(name,style.bold,style.italic);let first=char::decode_utf16(text.iter().copied()).filter_map(|c|c.ok()).find(|c|!c.is_whitespace()).map_or(32,|c|c as u32);
        if let Some(f)=self.spare.get(&(main,first)).copied()&&let Some(s)=self.try_shape(f,text,a)&&!s.missing{return (f,s);}
        let own=self.try_shape(main,text,a);if own.as_ref().is_some_and(|s|!s.missing){return (main,own.unwrap());}
        for n in SPARE{let f=self.face(n,style.bold,style.italic);if let Some(s)=self.try_shape(f,text,a)&&!s.missing{self.spare.insert((main,first),f);return (f,s);}}
        if let Some(s)=own{return (main,s);}
        // Nothing knows these letters: show them one by one without rules.
        let mut plain=a;plain._bitfield&=!0x3ff;let f=self.face("Segoe UI",style.bold,style.italic);let s=self.try_shape(f,text,plain).unwrap_or_else(||Shape{glyphs:vec![0;text.len()],adv:vec![EM/2;text.len()],off:vec![GOFFSET{du:0,dv:0};text.len()],clust:(0..text.len() as u16).collect(),vis:vec![std::mem::zeroed();text.len()],a:plain,missing:true});(f,s)
    }}
    pub fn shape(&mut self,store:&Store,r:Range<usize>)->Shaped{
        let units=store.units[r.clone()].to_vec();let n=units.len();let empty=store.look(if r.end<store.len(){r.end}else{r.end.saturating_sub(1)}).clone();let ef=self.face(&empty.font,empty.bold,empty.italic);let k=empty.size as f32*10.0;
        let mut out=Shaped{items:vec![],wide:vec![0.0;n+1],marks:vec![4;n+1],up:self.faces[ef].up*k,down:self.faces[ef].down*k,units:Rc::new(vec![])};if n==0{return out;}
        unsafe{
            let mut found=vec![std::mem::zeroed::<SCRIPT_ITEM>();n+2];let mut count=0;let control:SCRIPT_CONTROL=std::mem::zeroed();let state:SCRIPT_STATE=std::mem::zeroed();
            if ScriptItemize(units.as_ptr(),n as i32,n as i32+1,&control,&state,found.as_mut_ptr(),&mut count)!=0{count=1;found[0]=std::mem::zeroed();found[1].iCharPos=n as i32;}
            for i in 0..count as usize{
                let (from,to)=(found[i].iCharPos as usize,if i+1<count as usize{found[i+1].iCharPos as usize}else{n});let a=found[i].a;if from>=to{continue;}
                let mut attr=vec![std::mem::zeroed::<SCRIPT_LOGATTR>();to-from];ScriptBreak(units[from..].as_ptr(),(to-from) as i32,&a,attr.as_mut_ptr());
                for (j,v) in attr.iter().enumerate(){let v=v._bitfield;out.marks[from+j]=(v&1)|(v>>1&1)<<1|(v>>2&1)<<2;}
                let mut at=from;while at<to{
                    let end=store.look_end(r.start+at,r.start+to)-r.start;let style=store.look(r.start+at).clone();let mut size=style.size as f32*10.0;let mut raise=0.0;match style.script{Script::Normal=>{},Script::Super=>{raise=size*0.33;size*=0.66;},Script::Sub=>{raise=-size*0.14;size*=0.66;}}
                    if matches!(units[at],9|LINE|PAGE|OBJECT){
                        let object=units[at]==OBJECT;let f=self.face(&style.font,style.bold,style.italic);let (mut up,mut down)=(self.faces[f].up*size,self.faces[f].down*size);let mut w=0.0;if object&&let Some(img)=&style.image{let float=img.object.as_ref().is_some_and(|o|o.place.wrap!=crate::objects::INLINE);if !float{w=img.width as f32;up=img.height as f32;down=0.0;}}
                        out.wide[at]=w;out.marks[at]=4|if object||units[at]==9{1}else{0};out.items.push(Item{units:at..at+1,style,face:f,a,glyphs:vec![],adv:vec![],off:vec![],clust:vec![],vis:vec![],size,up,down,raise:0.0,level:(a.s._bitfield&31) as u8,object});at+=1;continue;
                    }
                    let mut stop=(at..end).find(|j|matches!(units[*j],9|LINE|PAGE|OBJECT)).unwrap_or(end);
                    // Letters of different scripts can have their own font.
                    let letter=|j:usize|char::decode_utf16(units[j..(j+2).min(n)].iter().copied()).next().and_then(|c|c.ok()).unwrap_or(' ');let name=docx::face_for_char(&style,letter(at)).to_owned();if style.script_fonts!=Default::default(){if let Some(j)=(at+1..stop).find(|j|!(0xdc00..0xe000).contains(&units[*j])&&docx::face_for_char(&style,letter(*j))!=name){stop=j;}}
                    if stop<n&&(0xdc00..0xe000).contains(&units[stop]){stop+=1;}
                    let (f,s)=self.best(&name,&style,&units[at..stop],a);let k=size/EM as f32;let adv:Vec<f32>=s.adv.iter().map(|v|*v as f32*k).collect();let rtl=s.a._bitfield>>10&1==1;
                    let mut j=0;while j<stop-at{let c=s.clust[j];let mut e=j+1;while e<stop-at&&s.clust[e]==c{e+=1;}let g=glyphs(&s.clust,s.glyphs.len(),rtl,j..e);out.wide[at+j]=adv[g].iter().sum();j=e;}
                    out.items.push(Item{units:at..stop,style,face:f,a:s.a,glyphs:s.glyphs,adv,off:s.off.iter().map(|o|(o.du as f32*k,o.dv as f32*k)).collect(),clust:s.clust,vis:s.vis,size,up:self.faces[f].up*size+raise.max(0.0),down:self.faces[f].down*size+(-raise).max(0.0),raise,level:(a.s._bitfield&31) as u8,object:false});at=stop;
                }
            }
        }
        // The system judges each stretch alone, so the start of one that follows a space or stands
        // between ideographs is never marked as a place to break.
        let wide=|u:u16|matches!(u,0x3040..=0x30ff|0x3400..=0x9fff|0xac00..=0xd7af);let starts:Vec<usize>=out.items.iter().map(|i|i.units.start).collect();
        for i in 1..n{if out.marks[i-1]&2!=0&&out.marks[i]&2==0{out.marks[i]|=1;}}for i in starts{if i>0&&wide(units[i])&&(wide(units[i-1])||units[i-1]<0x3000&&char::from_u32(units[i-1] as u32).is_some_and(|c|c.is_alphanumeric())){out.marks[i]|=1;}}
        // Compound words may be divided behind their hyphen.
        for i in 1..n{if matches!(units[i-1],0x2d|0x2013|0x2014)&&i>1&&units[i-2]>47&&units[i]>47{out.marks[i]|=1;}if (0xdc00..0xe000).contains(&units[i]){out.marks[i]=0;}}out.marks[n]=5;out.units=Rc::new(units);out
    }
    /// One line in one look: its glyphs from left to right, the place before each letter and the whole width, in parts of the size.
    pub fn line(&mut self,text:&str,family:&str,bold:bool,italic:bool)->(Vec<Drawn>,Vec<f32>,f32){
        let style=Style{font:family.into(),bold,italic,size:200,..Style::default()};let store=Store::one(&text.replace(|c:char|c<' '," "),style);let n=store.len();let p=self.shape(&store,0..n);let Some(r)=p.fill(0,f32::MAX,0.0,true,&Stops::default()) else{return (vec![],vec![0.0],0.0)};let k=1.0/2000.0;
        let mut of=vec![0usize;n+1];let mut u=0;let mut carets=vec![];for (i,c) in text.chars().enumerate(){carets.push(p.x_of(&r,u)*k);for _ in 0..c.len_utf16(){of[u]=i;u+=1;}}carets.push(p.x_of(&r,n)*k);let mut out=vec![];let mut wide=0.0f32;
        for b in &r.bits{let i=&p.items[b.item];let mut x=b.x;let mut owner=vec![0usize;i.glyphs.len()];let rtl=i.a._bitfield>>10&1==1;for j in 0..i.clust.len(){if j==0||i.clust[j]!=i.clust[j-1]{let mut e=j+1;while e<i.clust.len()&&i.clust[e]==i.clust[j]{e+=1;}for g in glyphs(&i.clust,i.glyphs.len(),rtl,j..e){owner[g]=of[i.units.start+j];}}}
            for (g,id) in i.glyphs.iter().enumerate(){out.push(Drawn{face:i.face,id:*id,x:(x+i.off[g].0)*k,y:i.off[g].1*k,adv:i.adv[g]*k,letter:owner[g]});x+=i.adv[g];}wide=wide.max(b.x+b.w);}(out,carets,wide*k)}
    /// The file of a font, when its licence lets it be put into a document.
    pub fn file(&mut self,face:usize)->Option<crate::pdf_text::Face>{unsafe{let old=SelectObject(self.dc,self.faces[face].font);let f=crate::pdf_text::load(self.dc);SelectObject(self.dc,old);f}}
    pub fn heights(&mut self,family:&str,bold:bool,italic:bool)->(f32,f32){let f=self.face(family,bold,italic);(self.faces[f].up,self.faces[f].down)}
    /// Draw one line with its left end and baseline at a place given in twips.
    pub unsafe fn draw(&mut self,dc:HDC,p:&Shaped,row:&Row,x:f32,base:f32,k:f32,ink:&dyn Fn(u32)->u32){unsafe{
        SetBkMode(dc,TRANSPARENT as i32);let align=SetTextAlign(dc,TA_BASELINE|TA_LEFT);
        for b in &row.bits{
            let i=&p.items[b.item];let px=|v:f32|(v*k).round() as i32;let y=px(base-i.raise);
            if let Some(c)=i.style.background{let r=RECT{left:px(x+b.x),top:px(base-row.up),right:px(x+b.x+b.w),bottom:px(base+row.down)};let q=CreateSolidBrush(swap(c));FillRect(dc,&r,q);DeleteObject(q);}
            if b.lead>0&&b.w>0.0{// Dots stand in the same places on every line.
                let height=(i.size*k).round().max(1.0) as i32;let names=&self.keys;let s=self.sharp.entry((i.face,height,false,false)).or_insert_with(||Sharp{font:make(&names[i.face],height,false,false),cache:null_mut()});let step=i.size*[0.0,0.27,0.4,0.5][b.lead.min(3) as usize];
                if b.lead==3{let q=CreateSolidBrush(swap(ink(i.style.color)));let t=px(base+i.size*0.08);let r=RECT{left:px(x+b.x),top:t,right:px(x+b.x+b.w),bottom:t+(15.0*k).round().max(1.0) as i32};FillRect(dc,&r,q);DeleteObject(q);}
                else{let first=((x+b.x+step*0.5)/step).ceil();let last=((x+b.x+b.w-step*0.5)/step).floor();let n=(last-first).max(0.0) as usize;if n>0{let sign=if b.lead==1{46u16}else{45};let text=vec![sign;n];let to=|j:usize|px((first+j as f32)*step);let dx:Vec<i32>=(0..n).map(|j|to(j+1)-to(j)).collect();let old=SelectObject(dc,s.font);SetTextColor(dc,swap(ink(i.style.color)));ExtTextOutW(dc,to(0),y,0,null(),text.as_ptr(),n as u32,dx.as_ptr());SelectObject(dc,old);}}
                continue;}
            if i.glyphs.is_empty(){continue;}let rtl=i.a._bitfield>>10&1==1;let g=glyphs(&i.clust,i.glyphs.len(),rtl,b.units.start-i.units.start..b.units.end-i.units.start);if g.is_empty(){continue;}
            let height=(i.size*k).round().max(1.0) as i32;let key=(i.face,height,i.style.underline,i.style.strike);if self.sharp.len()>300{self.sharp.clear();}
            let names=&self.keys;let s=self.sharp.entry(key).or_insert_with(||Sharp{font:make(&names[i.face],height,i.style.underline,i.style.strike),cache:null_mut()});
            let mut extra=vec![0.0f32;g.len()];if row.gap>0.0{for (n,u) in b.units.clone().enumerate(){let _=n;if p.marks[u]&2!=0&&u<row.units.end{let c=i.clust[u-i.units.start] as usize;if g.contains(&c){extra[c-g.start]+=row.gap;}}}}
            let mut at=x+b.x;let mut last=px(at);let from=last;let adv:Vec<i32>=g.clone().map(|n|{at+=i.adv[n]+extra[n-g.start];let to=px(at);let d=to-last;last=to;d}).collect();
            let off:Vec<GOFFSET>=i.off[g.clone()].iter().map(|o|GOFFSET{du:px(o.0),dv:px(o.1)}).collect();
            let old=SelectObject(dc,s.font);SetTextColor(dc,swap(ink(i.style.color)));ScriptTextOut(dc,&mut s.cache,from,y,0,null(),&i.a,null(),0,i.glyphs[g.clone()].as_ptr(),g.len() as i32,adv.as_ptr(),null(),off.as_ptr());SelectObject(dc,old);
        }SetTextAlign(dc,align);
    }}
}
fn swap(c:u32)->u32{(c&0xff)<<16|c&0xff00|c>>16&0xff}
/// The glyphs of some letters. In right to left text they run the other way.
fn glyphs(clust:&[u16],count:usize,rtl:bool,r:Range<usize>)->Range<usize>{if r.is_empty()||clust.is_empty(){return 0..0;}
    if rtl{let hi=clust[r.start] as usize+1;let lo=clust.get(r.end).map_or(0,|c|*c as usize+1);lo.min(hi)..hi}else{let lo=clust[r.start] as usize;let hi=clust.get(r.end).map_or(count,|c|*c as usize);lo..hi.max(lo)}}
impl Shaped{
    pub fn len(&self)->usize{self.units.len()}
    pub fn stop(&self,at:usize)->bool{self.marks.get(at).is_none_or(|m|m&4!=0)}
    /// Width of the tab at `i` when it begins at `x`, and what fills it. The words behind it end at `to`.
    fn tab(&self,i:usize,x:f32,s:&Stops,to:usize)->(f32,u8){
        let own=s.tabs.iter().find(|t|t.at as f32>x+0.5);if s.hang>x+0.5&&own.is_none_or(|t|t.at as f32>s.hang){return (s.hang-x,0);}
        let Some(t)=own else{return (((x/TAB_STOP+0.001).floor()+1.0)*TAB_STOP-x,0)};
        // The last stop of a wider paper still ends at the edge of this one.
        let mut at=t.at as f32;if t.kind==2&&s.edge>0.0&&at>s.edge&&x<s.edge{at=s.edge;}if t.kind==0{return (at-x,t.lead);}
        let end=(i+1..to).find(|k|matches!(self.units[*k],9|LINE|PAGE)).unwrap_or(to);let mut e=end;while e>i+1&&self.units[e-1]==32{e-=1;}
        let wide:f32=match t.kind{3=>{let e=(i+1..e).find(|k|matches!(self.units[*k],46|44)&&self.units.get(*k+1).is_none_or(|u|(48..58).contains(u))).unwrap_or(e);self.wide[i+1..e].iter().sum()}_=>self.wide[i+1..e].iter().sum()};
        ((at-x-if t.kind==1{wide/2.0}else{wide}).max(0.0),t.lead)
    }
    /// One line from `from`, at most `width` wide. `origin` is its distance from the margin, for tabs.
    /// None: not even the first word fits, and the caller said that there is a wider place.
    pub fn fill(&self,from:usize,width:f32,origin:f32,must:bool,stops:&Stops)->Option<Row>{
        let n=self.len();let mut x=0.0f32;let mut can=from;let mut i=from;let mut end=n;
        while i<n{
            let u=self.units[i];if self.marks[i]&1!=0&&i>from{can=i;}if matches!(u,LINE|PAGE){end=i+1;break;}
            let w=if u==9{self.tab(i,origin+x,stops,n).0}else{self.wide[i]};let mut next=i+1;while next<n&&self.marks[next]&4==0&&self.wide[next]==0.0{next+=1;}
            if self.marks[i]&2==0&&x+w>width+0.5{if u==9&&i>from{can=i;}if can>from{end=can;}else if !must{return None;}else{end=if i>from{i}else{next};}break;}
            x+=w;i=next;
        }
        Some(self.row(from..end,origin,stops))
    }
    fn row(&self,r:Range<usize>,origin:f32,stops:&Stops)->Row{
        let mut tail=r.end;while tail>r.start&&(self.marks[tail-1]&2!=0&&self.units[tail-1]!=9||matches!(self.units[tail-1],LINE|PAGE)){tail-=1;}
        let from=self.items.partition_point(|i|i.units.end<=r.start);let mut parts:Vec<Bit>=vec![];let mut x=0.0;let (mut up,mut down)=(0.0f32,0.0f32);
        for (k,i) in self.items.iter().enumerate().skip(from).take_while(|v|v.1.units.start<r.end){let u=i.units.start.max(r.start)..i.units.end.min(r.end);let (w,lead)=if self.units[u.start]==9{self.tab(u.start,origin+x,stops,r.end)}else{(self.wide[u.clone()].iter().sum(),0)};x+=w;up=up.max(i.up);down=down.max(i.down);parts.push(Bit{item:k,units:u,x:0.0,w,lead});}
        if parts.is_empty(){(up,down)=(self.up,self.down);}
        let w:f32={let mut x=0.0;for b in &parts{if b.units.start>=tail{break;}x+=if b.units.end<=tail{b.w}else{self.wide[b.units.start..tail].iter().sum()};}x};
        if parts.iter().any(|b|self.items[b.item].level>0){let levels:Vec<u8>=parts.iter().map(|b|self.items[b.item].level).collect();let mut order=vec![0i32;parts.len()];unsafe{ScriptLayout(levels.len() as i32,levels.as_ptr(),order.as_mut_ptr(),null_mut());}parts=order.iter().map(|i|parts[*i as usize].clone()).collect();}
        let mut x=0.0;for b in &mut parts{b.x=x;x+=b.w;}Row{units:r,w,bits:parts,up,down,gap:0.0}
    }
    /// Widen the spaces of a line so that it reaches `width`.
    pub fn justify(&self,row:&mut Row,width:f32){
        let mut tail=row.units.end;while tail>row.units.start&&self.marks[tail-1]&2!=0{tail-=1;}let from=(row.units.start..tail).rev().find(|i|self.units[*i]==9).map_or(row.units.start,|i|i+1);
        let count=(from..tail).filter(|i|self.marks[*i]&2!=0).count();let free=width-row.w;if count==0||free<=0.0||from>row.units.start{return;}row.gap=free/count as f32;row.w=width;let mut x=0.0;
        for b in &mut row.bits{b.x=x;b.w+=b.units.clone().filter(|u|self.marks[*u]&2!=0).count() as f32*row.gap;x+=b.w;}
    }
    /// Distance of a cursor place from the left end of its line.
    pub fn x_of(&self,row:&Row,at:usize)->f32{
        let Some(b)=row.bits.iter().find(|b|b.units.contains(&at)).or_else(||row.bits.iter().max_by_key(|b|b.units.end)) else{return 0.0};let i=&self.items[b.item];let rtl=!i.glyphs.is_empty()&&i.a._bitfield>>10&1==1;
        let part:f32=if at>=b.units.end{b.w}else if self.units[b.units.start]==9{0.0}else{(b.units.start..at).map(|u|self.wide[u]+if self.marks[u]&2!=0{row.gap}else{0.0}).sum()};if rtl{b.x+b.w-part}else{b.x+part}
    }
    /// The cursor place nearest to a distance from the left end.
    pub fn at_x(&self,row:&Row,x:f32)->usize{
        let last=row.units.end;let hard=last>row.units.start&&matches!(self.units[last-1],LINE|PAGE);let end=if hard{last-1}else if last<self.len(){(row.units.start..last).rev().find(|i|self.stop(*i)).unwrap_or(last)}else{last};
        (row.units.start..=end).filter(|i|self.stop(*i)).min_by(|a,b|(self.x_of(row,*a)-x).abs().total_cmp(&(self.x_of(row,*b)-x).abs())).unwrap_or(row.units.start)
    }
}
#[cfg(test)]mod tests{use super::*;use crate::docx::Document;use windows_sys::Win32::{System::LibraryLoader::*,UI::WindowsAndMessaging::*};
fn rows(p:&Shaped,width:f32)->Vec<Row>{let mut v:Vec<Row>=vec![];let mut at=0;while at<p.len(){let r=p.fill(at,width,0.0,true,&Stops::default()).unwrap();assert!(r.units.end>at);at=r.units.end;v.push(r);}v}
/// Line ends that the Windows control chooses when it measures for a fine printer.
unsafe fn reference(d:&Document,width:f32,printer:bool)->Vec<usize>{unsafe{
    let w=|s:&str|s.encode_utf16().chain([0]).collect::<Vec<u16>>();LoadLibraryW(w("Msftedit.dll").as_ptr());let h=CreateWindowExW(0,w("RICHEDIT50W").as_ptr(),w("").as_ptr(),WS_POPUP|4,0,0,900,900,null_mut(),null_mut(),GetModuleHandleW(null()),null());
    #[repr(C,packed(4))]struct S{cookie:usize,error:u32,cb:Option<unsafe extern "system" fn(usize,*mut u8,i32,*mut i32)->u32>}struct D(Vec<u8>,usize);unsafe extern "system" fn cb(c:usize,b:*mut u8,n:i32,o:*mut i32)->u32{unsafe{let d=&mut *(c as *mut D);let m=(n as usize).min(d.0.len()-d.1);std::ptr::copy_nonoverlapping(d.0.as_ptr().add(d.1),b,m);d.1+=m;*o=m as i32;0}}
    let mut data=D(docx::to_rtf(d),0);let mut s=S{cookie:&mut data as *mut _ as usize,error:0,cb:Some(cb)};SendMessageW(h,WM_USER+73,2,&mut s as *mut _ as isize);
    let dc=if printer{CreateICW(w("WINSPOOL").as_ptr(),w("Microsoft Print to PDF").as_ptr(),null(),null())}else{CreateICW(w("DISPLAY").as_ptr(),null(),null(),null())};if dc.is_null(){DestroyWindow(h);return vec![];}SendMessageW(h,WM_USER+72,dc as usize,width as isize);let n=SendMessageW(h,186,0,0);let v=(1..n).map(|i|SendMessageW(h,187,i as usize,0) as usize).collect();DestroyWindow(h);DeleteDC(dc);v}}
/// Each line is judged on its own, from where the control begins it: otherwise one line that
/// differs by a rounding would shift and count all lines after it. The control rounds letters
/// to the pixels of its device, so a fine device is the strict comparison and a screen the loose one.
#[test]fn lines_break_like_the_windows_control(){
    let text="The quarterly report describes how the new office behaves when long paragraphs are divided into lines, and which words have to move to the next one. It mentions well-known, up-to-date examples (with brackets), numbers such as 1,234.56 and 50%, and ends without anything special. ".repeat(3);
    let mut f=Shaper::default();for (printer,least) in [(true,95),(false,80)]{let (mut all,mut good)=(0,0);
        for font in ["Calibri","Times New Roman","Arial","Cambria","Segoe UI"]{for size in [20u16,22,24,28]{for width in [9026.0f32,6000.0,4300.0]{
            let mut d=Document::from_text(&text);d.paragraphs[0].runs[0].style.font=font.into();d.paragraphs[0].runs[0].style.size=size;let s=Store::load(&d);let p=f.shape(&s,0..s.len());let mut from=0;
            for e in unsafe{reference(&d,width,printer)}{all+=1;good+=(p.fill(from,width,0.0,true,&Stops::default()).unwrap().units.end==e) as usize;from=e;}}}}
        if printer&&all==0{eprintln!("NOT COMPARED: no fine printer device here");continue;}eprintln!("line ends equal, fine device {printer}: {good} of {all}");assert!(all>500&&good*100>=all*least,"fine device {printer}: {good} of {all}");}}
#[test]fn a_word_after_a_space_may_begin_a_line(){let s=Store::load(&Document::from_text("examples (with 1,234 and \"quoted\" words"));let p=Shaper::default().shape(&s,0..s.len());for i in 1..p.len(){if p.units[i-1]==32&&p.units[i]!=32{assert!(p.marks[i]&1!=0,"{i}");}}}
#[test]fn every_script_has_places_and_letters(){
    let mut d=Document::from_text("Plain தமிழ் மொழி العربية في السطر 😀 日本語 end\tafter\u{b}x");d.paragraphs[0].runs[0].style.size=24;let s=Store::load(&d);let mut f=Shaper::default();let p=f.shape(&s,0..s.len());assert!(p.items.iter().all(|i|i.glyphs.iter().all(|g|*g!=0)),"every letter has a picture in some font");
    for width in [900.0,2500.0,20000.0]{let v=rows(&p,width);assert_eq!(v.last().unwrap().units.end,s.len());for r in &v{let total:f32=r.bits.iter().map(|b|b.w).sum();for at in r.units.clone().filter(|i|p.stop(*i)&&p.units[*i]!=LINE){let x=p.x_of(r,at);assert!(x>=-0.5&&x<=total+0.5);let back=p.at_x(r,x);assert!((p.x_of(r,back)-x).abs()<1.0,"{at} {back}");}}}
    let r=&rows(&p,20000.0)[0];let a="Plain தமிழ் மொழி ".encode_utf16().count();assert!(p.x_of(r,a+1)<p.x_of(r,a),"Arabic runs to the left");}
#[test]fn justified_lines_reach_both_ends(){let s=Store::load(&Document::from_text(&"some words to spread ".repeat(12)));let p=Shaper::default().shape(&s,0..s.len());let mut v=rows(&p,5000.0);p.justify(&mut v[0],5000.0);let r=&v[0];let end=(r.units.start..r.units.end).rev().find(|i|p.units[*i]!=32).unwrap()+1;assert!((p.x_of(r,end)-5000.0).abs()<2.0,"{}",p.x_of(r,end));}
}

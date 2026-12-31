//! Equations. They are typed on one line, such as `x=(-b+-sqrt(b^2-4a c))/(2a)`,
//! drawn in two dimensions, and stored in documents as Office Math.
use serde::{Serialize,Deserialize};
use std::{io,ptr::{null,null_mut}};
use std::result::Result::Ok;
use roxmltree::Node;
use windows_sys::Win32::Graphics::GdiPlus::*;
use crate::objects::{self,Object,Kind};
pub const MATH:&str="http://schemas.openxmlformats.org/officeDocument/2006/math";
const W:&str="http://schemas.openxmlformats.org/wordprocessingml/2006/main";
/// `size` in half points.
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]pub struct Equation{pub text:String,pub size:u16,pub color:u32}
type Row=Vec<M>;
#[derive(Clone,Debug,PartialEq)]enum M{
    /// One letter, number or sign; or a word, which stands upright.
    Text(String,bool),Frac(Row,Row),Script(Row,Option<Row>,Option<Row>),Root(Option<Row>,Row),Nary(char,Option<Row>,Option<Row>,Row),Fence(char,char,Row),Accent(char,Row),Matrix(Vec<Vec<Row>>)}
fn bad(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}

// ---- the line of text
const NAMES:&[(&str,char)]=&[("alpha",'α'),("beta",'β'),("gamma",'γ'),("delta",'δ'),("epsilon",'ε'),("zeta",'ζ'),("eta",'η'),("theta",'θ'),("iota",'ι'),("kappa",'κ'),("lambda",'λ'),("mu",'μ'),("nu",'ν'),("xi",'ξ'),("pi",'π'),("rho",'ρ'),("sigma",'σ'),("tau",'τ'),("phi",'φ'),("chi",'χ'),("psi",'ψ'),("omega",'ω'),
    ("Gamma",'Γ'),("Delta",'Δ'),("Theta",'Θ'),("Lambda",'Λ'),("Xi",'Ξ'),("Pi",'Π'),("Sigma",'Σ'),("Phi",'Φ'),("Psi",'Ψ'),("Omega",'Ω'),
    ("infinity",'∞'),("inf",'∞'),("partial",'∂'),("nabla",'∇'),("times",'×'),("cdot",'⋅'),("div",'÷'),("in",'∈'),("notin",'∉'),("subset",'⊂'),("union",'∪'),("intersect",'∩'),("forall",'∀'),("exists",'∃'),("degree",'°'),("approx",'≈'),("equiv",'≡'),("propto",'∝'),("angle",'∠'),("dots",'…')];
const WORDS:&[&str]=&["sin","cos","tan","cot","sec","csc","arcsin","arccos","arctan","sinh","cosh","tanh","log","ln","exp","min","max","lim","det","dim","gcd","mod"];
const NARY:&[(&str,char)]=&[("sum",'∑'),("prod",'∏'),("int",'∫'),("iint",'∬'),("oint",'∮')];
const ACCENTS:&[(&str,char)]=&[("vec",'\u{20d7}'),("bar",'\u{305}'),("hat",'\u{302}'),("dot",'\u{307}'),("ddot",'\u{308}'),("tilde",'\u{303}')];
const SIGNS:&[(&str,char)]=&[("<=>",'⇔'),("<->",'↔'),("->",'→'),("<-",'←'),("=>",'⇒'),("<=",'≤'),(">=",'≥'),("!=",'≠'),("+-",'±'),("-+",'∓'),("~=",'≈'),("...",'…'),("-",'−'),("*",'∗')];
fn known(w:&str)->bool{NAMES.iter().any(|v|v.0==w)||WORDS.contains(&w)||NARY.iter().any(|v|v.0==w)||ACCENTS.iter().any(|v|v.0==w)||matches!(w,"sqrt"|"root"|"matrix")}
struct Parser<'a>{s:&'a [char],i:usize,depth:usize}
impl Parser<'_>{
    fn peek(&self)->Option<char>{self.s.get(self.i).copied()}
    fn space(&mut self){while self.peek().is_some_and(char::is_whitespace){self.i+=1;}}
    fn eat(&mut self,c:char)->bool{self.space();if self.peek()==Some(c){self.i+=1;true}else{false}}
    fn need(&mut self,c:char)->io::Result<()>{if self.eat(c){Ok(())}else{Err(bad(&format!("A \u{201c}{c}\u{201d} is missing.")))}}
    fn row(&mut self,stop:&[char])->io::Result<Row>{
        self.depth+=1;if self.depth>40{return Err(bad("The equation is nested too deeply."));}let mut v=vec![];
        loop{self.space();match self.peek(){None=>break,Some(c) if stop.contains(&c)=>break,_=>v.extend(self.term()?)}}self.depth-=1;Ok(v)
    }
    /// A part with its raised, lowered or divided neighbours.
    fn term(&mut self)->io::Result<Row>{
        let mut a=self.scripted()?;while self.eat('/'){let b=self.scripted()?;a=vec![M::Frac(bare(a),bare(b))];}Ok(a)
    }
    fn scripted(&mut self)->io::Result<Row>{
        let a=self.atom()?;let (mut sub,mut sup)=(None,None);self.limits(&mut sub,&mut sup)?;
        if sub.is_none()&&sup.is_none(){return Ok(a);}if a.is_empty(){return Err(bad("Something must stand before ^ or _."));}Ok(vec![M::Script(a,sub,sup)])
    }
    fn limits(&mut self,sub:&mut Option<Row>,sup:&mut Option<Row>)->io::Result<()>{loop{if sub.is_none()&&self.eat('_'){*sub=Some(bare(self.atom()?));}else if sup.is_none()&&self.eat('^'){*sup=Some(bare(self.atom()?));}else{return Ok(());}}}
    fn argument(&mut self,stop:&[char])->io::Result<Row>{self.row(stop)}
    fn atom(&mut self)->io::Result<Row>{
        self.space();let Some(c)=self.peek() else{return Err(bad("The equation ends too early."))};let one=|t:String|Ok(vec![M::Text(t,false)]);
        if c.is_ascii_alphabetic()||c=='\\'{
            if c=='\\'{self.i+=1;}let from=self.i;while self.peek().is_some_and(|c|c.is_ascii_alphabetic()){self.i+=1;}let w:String=self.s[from..self.i].iter().collect();
            if let Some(v)=NARY.iter().find(|v|v.0==w){let (mut a,mut b)=(None,None);self.limits(&mut a,&mut b)?;self.space();let body=if self.peek().is_none_or(|c|")]},;".contains(c)){vec![]}else{bare_group(self.term()?)};return Ok(vec![M::Nary(v.1,a,b,body)]);}
            if let Some(v)=NAMES.iter().find(|v|v.0==w){return one(v.1.into());}if WORDS.contains(&w.as_str()){return Ok(vec![M::Text(w,true)]);}
            if known(&w)&&{self.space();self.peek()==Some('(')}{self.i+=1;
                if w=="matrix"{let mut rows=vec![vec![]];loop{let cell=self.argument(&[',',';',')'])?;rows.last_mut().unwrap().push(cell);if self.eat(','){}else if self.eat(';'){rows.push(vec![]);}else{self.need(')')?;break;}}
                    if rows.len()>12||rows.iter().any(|r|r.len()!=rows[0].len()||r.len()>12){return Err(bad("All rows of a matrix need the same number of entries, up to 12."));}return Ok(vec![M::Matrix(rows)]);}
                if w=="root"{let n=self.argument(&[','])?;self.need(',')?;let b=self.argument(&[')'])?;self.need(')')?;return Ok(vec![M::Root(Some(n),b)]);}
                let b=self.argument(&[')'])?;self.need(')')?;return Ok(vec![if w=="sqrt"{M::Root(None,b)}else{M::Accent(ACCENTS.iter().find(|v|v.0==w).unwrap().1,b)}]);}
            if from==self.i{return Err(bad("A name must follow \\."));}
            // Unknown words are products of single letters.
            self.i=from+1;return one(self.s[from].into());
        }
        if c.is_ascii_digit(){let from=self.i;while self.peek().is_some_and(|c|c.is_ascii_digit()||c=='.'&&self.s.get(self.i+1).is_some_and(|d|d.is_ascii_digit())){self.i+=1;}return one(self.s[from..self.i].iter().collect());}
        if c=='"'{self.i+=1;let from=self.i;while self.peek().is_some_and(|c|c!='"'){self.i+=1;}let t:String=self.s[from..self.i].iter().collect();self.need('"')?;if t.is_empty(){return Err(bad("The quotation marks are empty."));}return Ok(vec![M::Text(t,true)]);}
        if c=='{'{self.i+=1;let r=self.row(&['}'])?;self.need('}')?;return Ok(r);}
        for (a,b) in PAIRS{if c==a&&(a!='|'||self.s[self.i+1..].contains(&'|')){self.i+=1;let r=self.row(&[b])?;self.need(b)?;return Ok(vec![M::Fence(a,b,r)]);}}
        if ")]}/^_".contains(c){return Err(bad(&format!("\u{201c}{c}\u{201d} is not expected here.")));}
        for (t,s) in SIGNS{let n=t.chars().count();if self.s[self.i..].iter().take(n).copied().eq(t.chars()){self.i+=n;return one((*s).into());}}
        self.i+=1;one(c.into())
    }
}
const PAIRS:[(char,char);5]=[('(',')'),('[',']'),('|','|'),('⌊','⌋'),('⟨','⟩')];
/// Round brackets that only hold an operand together are not shown.
fn bare(mut r:Row)->Row{if r.len()==1&&matches!(r[0],M::Fence('(',')',_))&&let Some(M::Fence(_,_,b))=r.pop(){return b;}r}
fn bare_group(r:Row)->Row{r}
fn parse(t:&str)->io::Result<Row>{let s:Vec<char>=t.chars().map(|c|match c{'\r'|'\n'=>' ','\u{201c}'|'\u{201d}'=>'"',c=>c}).collect();if s.len()>2000{return Err(bad("The equation is too long."));}let mut p=Parser{s:&s,i:0,depth:0};let r=p.row(&[])?;if r.is_empty(){return Err(bad("Type an equation first."));}Ok(r)}
fn letters(m:&M)->Option<&str>{match m{M::Text(t,false) if t.len()==1&&t.as_bytes()[0].is_ascii_alphabetic()=>Some(t),_=>None}}
fn line(r:&[M])->String{
    let mut s=String::new();let mut i=0;
    while i<r.len(){
        if letters(&r[i]).is_some(){let mut j=i;let mut w=String::new();while let Some(t)=r.get(j).and_then(letters){w.push_str(t);j+=1;}if s.ends_with(|c:char|c.is_ascii_alphabetic()){s.push(' ');}
            // Letters stay apart where together they would be read as a name.
            if known(&w){for (k,c) in w.chars().enumerate(){if k>0{s.push(' ');}s.push(c);}}else{s.push_str(&w);}i=j;continue;}
        let t=item(&r[i]);let gap=t.starts_with(|c:char|c.is_ascii_alphabetic())&&s.ends_with(|c:char|c.is_ascii_alphabetic())||t.starts_with(|c:char|c.is_ascii_digit())&&s.ends_with(|c:char|c.is_ascii_digit()||c=='.')||t.starts_with('(')&&s.ends_with(|c:char|c.is_ascii_alphabetic());if gap{s.push(' ');}
        s.push_str(&t);i+=1;
    }s
}
fn single(r:&[M])->bool{matches!(r,[M::Text(..)|M::Root(..)|M::Accent(..)|M::Matrix(_)])}
fn operand(r:&[M])->String{if single(r){line(r)}else{format!("({})",line(r))}}
fn item(m:&M)->String{
    let limits=|a:&Option<Row>,b:&Option<Row>|format!("{}{}",a.as_ref().map_or(String::new(),|r|format!("_{}",operand(r))),b.as_ref().map_or(String::new(),|r|format!("^{}",operand(r))));
    match m{M::Text(t,true) if !WORDS.contains(&t.as_str())=>format!("\"{t}\""),M::Text(t,_)=>t.clone(),M::Frac(a,b)=>format!("{}/{}",operand(a),operand(b)),
        M::Script(a,b,c)=>format!("{}{}",if single(a)||matches!(a[..],[M::Fence(..)]){line(a)}else{format!("{{{}}}",line(a))},limits(b,c)),
        M::Root(None,b)=>format!("sqrt({})",line(b)),M::Root(Some(n),b)=>format!("root({},{})",line(n),line(b)),
        M::Nary(c,a,b,e)=>format!("{}{}{}",NARY.iter().find(|v|v.1==*c).map_or("sum",|v|v.0),limits(a,b),if e.is_empty(){"{}".into()}else{format!(" {}",if e.len()==1{line(e)}else{format!("{{{}}}",line(e))})}),
        M::Fence(a,b,r)=>format!("{a}{}{b}",line(r)),M::Accent(c,r)=>format!("{}({})",ACCENTS.iter().find(|v|v.1==*c).map_or("hat",|v|v.0),line(r)),
        M::Matrix(v)=>format!("matrix({})",v.iter().map(|r|r.iter().map(|c|line(c)).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join(";"))}
}

// ---- drawing
const FACE:&str="Cambria";
enum Op{Text{x:f32,y:f32,size:f32,tall:f32,text:String,italic:bool},Line(Vec<(f32,f32)>,f32)}
/// A drawn part: width, height above and below the line, and what to draw relative to its start on the line.
#[derive(Default)]struct Laid{w:f32,up:f32,down:f32,ops:Vec<Op>}
impl Laid{fn put(&mut self,o:Laid,dx:f32,dy:f32){for p in o.ops{self.ops.push(match p{Op::Text{x,y,size,tall,text,italic}=>Op::Text{x:x+dx,y:y+dy,size,tall,text,italic},Op::Line(v,t)=>Op::Line(v.into_iter().map(|(x,y)|(x+dx,y+dy)).collect(),t)});}self.up=self.up.max(o.up-dy);self.down=self.down.max(o.down+dy);self.w=self.w.max(dx+o.w);}}
struct Pen2{g:*mut GpGraphics,sf:*mut GpStringFormat}
impl Pen2{unsafe fn new(g:*mut GpGraphics)->Self{unsafe{let mut base=null_mut();GdipStringFormatGetGenericTypographic(&mut base);let mut sf=null_mut();GdipCloneStringFormat(base,&mut sf);GdipSetStringFormatFlags(sf,0x800|0x4000|0x1000);Self{g,sf}}}
    unsafe fn font<T>(&self,size:f32,italic:bool,f:impl FnOnce(*mut GpFont,f32)->T)->Option<T>{unsafe{let w:Vec<u16>=FACE.encode_utf16().chain(Some(0)).collect();let mut fam=null_mut();if GdipCreateFontFamilyFromName(w.as_ptr(),null_mut(),&mut fam)!=0&&GdipGetGenericFontFamilySerif(&mut fam)!=0{return None;}let style=if italic{2}else{0};let (mut em,mut asc)=(0u16,0u16);GdipGetEmHeight(fam,style,&mut em);GdipGetCellAscent(fam,style,&mut asc);let mut font=null_mut();let ok=GdipCreateFont(fam,size,style,UnitWorld,&mut font)==0;let r=ok.then(||f(font,asc as f32/em.max(1) as f32*size));if ok{GdipDeleteFont(font);}GdipDeleteFontFamily(fam);r}}
    unsafe fn width(&self,t:&str,size:f32,italic:bool)->f32{unsafe{let w:Vec<u16>=t.encode_utf16().collect();self.font(size,italic,|f,_|{let q=RectF{X:0.0,Y:0.0,Width:1e6,Height:1e6};let mut b:RectF=std::mem::zeroed();GdipMeasureString(self.g,w.as_ptr(),w.len() as i32,f,&q,self.sf,&mut b,null_mut(),null_mut());b.Width}).unwrap_or(size*0.5*w.len() as f32)}}
}
impl Drop for Pen2{fn drop(&mut self){unsafe{GdipDeleteStringFormat(self.sf);}}}
unsafe fn glyph(p:&Pen2,t:&str,size:f32,tall:f32,italic:bool)->Laid{unsafe{let w=p.width(t,size,italic);Laid{w:if italic{w+size*0.03}else{w},up:size*0.72,down:size*0.22,ops:vec![Op::Text{x:0.0,y:0.0,size,tall,text:t.into(),italic}]}}}
/// Height of the middle of signs such as + and = above the line.
const AXIS:f32=0.26;
unsafe fn fence(p:&Pen2,c:char,size:f32,up:f32,down:f32)->Laid{unsafe{
    let need=(up-size*AXIS).max(down+size*AXIS)*2.0;let k=(need/(size*1.0)).max(1.0);let w=p.width(&c.to_string(),size,false);if k<1.12{return glyph(p,&c.to_string(),size,1.0,false);}
    // The sign itself is centred on the axis and drawn taller.
    let y=size*AXIS*(k-1.0);Laid{w,up:size*AXIS+need/2.0,down:need/2.0-size*AXIS,ops:vec![Op::Text{x:0.0,y,size,tall:k,text:c.to_string(),italic:false}]}
}}
unsafe fn lay(p:&Pen2,r:&[M],size:f32)->Laid{unsafe{
    let mut out=Laid{w:0.0,up:size*0.72,down:size*0.22,ops:vec![]};
    for (i,m) in r.iter().enumerate(){
        let (mut left,mut right)=(0.0,0.0);if let M::Text(t,up)=m{let c=t.chars().next().unwrap_or(' ');let sign="+−±∓=≠≈≡≤≥<>→←↔⇒⇔∈∉⊂∪∩×÷⋅∗∝".contains(c);if sign&&i>0&&i+1<r.len(){left=size*0.2;right=size*0.2;}else if ",;".contains(c){right=size*0.18;}else if *up{left=if i>0{size*0.12}else{0.0};right=if matches!(r.get(i+1),Some(M::Fence(..))|None){0.0}else{size*0.14};}}
        let b=part(p,m,size);let x=out.w+left;let w=b.w;out.put(b,x,0.0);out.w=x+w+right;
    }out
}}
unsafe fn part(p:&Pen2,m:&M,size:f32)->Laid{unsafe{
    let small=(size*0.7).max(80.0);let bar=(size*0.045).max(8.0);let mut o=Laid::default();
    match m{
        M::Text(t,up)=>return glyph(p,t,size,1.0,!up&&t.chars().all(|c|c.is_alphabetic()&&!('Α'..='Ω').contains(&c))),
        M::Frac(a,b)=>{let k=if size>200.0{0.92}else{0.85};let (a,b)=(lay(p,a,size*k),lay(p,b,size*k));let w=a.w.max(b.w)+size*0.2;let y=-size*AXIS;let (ax,bx)=((w-a.w)/2.0,(w-b.w)/2.0);let (ay,by)=(y-a.down-size*0.1,y+b.up+size*0.1);o.put(a,ax+size*0.05,ay);o.put(b,bx+size*0.05,by);o.ops.push(Op::Line(vec![(size*0.05,y),(w+size*0.05,y)],bar));o.w=w+size*0.1;}
        M::Script(a,b,c)=>{let limit=matches!(&a[..],[M::Text(t,true)] if matches!(t.as_str(),"lim"|"min"|"max"));let base=lay(p,a,size);let (w,up,down)=(base.w,base.up,base.down);
            if limit&&c.is_none()&&let Some(b)=b{let b=lay(p,b,small);let full=w.max(b.w);let (x,bw,bu)=((full-w)/2.0,b.w,b.up);o.put(base,x,0.0);o.put(b,(full-bw)/2.0,size*0.1+bu);o.w=full;return o;}
            o.put(base,0.0,0.0);let gap=size*0.03;if let Some(b)=b{let b=lay(p,b,small);let y=(down-size*0.22)+size*0.2+(b.up-small*0.72)*0.8;o.put(b,w+gap,y);}if let Some(c)=c{let c=lay(p,c,small);let y=(up-size*0.72)+size*0.36+(c.down-small*0.22);o.put(c,w+gap,-y);}o.w+=size*0.04;}
        M::Root(n,b)=>{let b=lay(p,b,size);let (up,down)=(b.up+size*0.12,b.down+size*0.04);let mut x=0.0;if let Some(n)=n{let n=lay(p,n,size*0.6);x=(n.w-size*0.22).max(0.0);let y=-(up+down)*0.45+down-size*0.06;o.put(n,0.0,y);}
            let lead=size*0.55;o.ops.push(Op::Line(vec![(x,-(up+down)*0.35+down),(x+size*0.13,-(up+down)*0.42+down),(x+size*0.3,down),(x+lead,-up),(x+lead+b.w+size*0.08,-up)],bar));let w=b.w;o.put(b,x+lead,0.0);o.up=o.up.max(up+bar);o.down=o.down.max(down+bar/2.0);o.w=x+lead+w+size*0.12;}
        M::Nary(c,a,b,e)=>{let big=size*if matches!(c,'∑'|'∏'){1.45}else{1.7};let s=glyph(p,&c.to_string(),big,1.0,false);let y=big*AXIS-size*AXIS;let side=!matches!(c,'∑'|'∏');let (sw,su,sd)=(s.w,big*0.78-y,big*0.24+y);let low=a.as_ref().map(|r|lay(p,r,small));let high=b.as_ref().map(|r|lay(p,r,small));
            if side{o.put(s,0.0,y);o.up=su;o.down=sd;let mut w=sw;if let Some(h)=high{let hw=h.w;o.put(h,sw+size*0.06,-su+small*0.55);w=w.max(sw+hw+size*0.06);}if let Some(l)=low{let lw=l.w;o.put(l,sw-size*0.1,sd+small*0.05);w=w.max(sw+lw-size*0.1);}o.w=w+size*0.1;}
            else{let w=sw.max(low.as_ref().map_or(0.0,|l|l.w)).max(high.as_ref().map_or(0.0,|l|l.w));o.put(s,(w-sw)/2.0,y);o.up=su;o.down=sd;if let Some(h)=high{let (x,d)=((w-h.w)/2.0,h.down);o.put(h,x,-su-d-size*0.04);}if let Some(l)=low{let (x,u)=((w-l.w)/2.0,l.up);o.put(l,x,sd+u+size*0.04);}o.w=w+size*0.12;}
            let e=lay(p,e,size);let x=o.w;o.put(e,x,0.0);}
        M::Fence(a,b,r)=>{let r=lay(p,r,size);let (l,q)=(fence(p,*a,size,r.up,r.down),fence(p,*b,size,r.up,r.down));let (lw,rw)=(l.w,r.w);o.put(l,0.0,0.0);o.put(r,lw+size*0.02,0.0);let x=lw+rw+size*0.04;o.put(q,x,0.0);}
        M::Accent(c,r)=>{let r=lay(p,r,size);let (w,up)=(r.w,r.up);let tall=size*0.1;o.put(r,0.0,0.0);let y=-up-size*0.02;let mid=w/2.0+size*0.05;let l=(w*0.42).max(size*0.18);let line=|v:Vec<(f32,f32)>|Op::Line(v,bar);match c{'\u{305}'=>o.ops.push(line(vec![(0.0,y),(w,y)])),'\u{20d7}'=>{o.ops.push(line(vec![(mid-l,y),(mid+l,y)]));o.ops.push(line(vec![(mid+l-tall*0.7,y-tall*0.5),(mid+l,y),(mid+l-tall*0.7,y+tall*0.5)]));},'\u{302}'=>o.ops.push(line(vec![(mid-size*0.14,y),(mid,y-tall),(mid+size*0.14,y)])),
                '\u{303}'=>o.ops.push(line(vec![(mid-size*0.16,y),(mid-size*0.08,y-tall*0.7),(mid+size*0.08,y),(mid+size*0.16,y-tall*0.7)])),'\u{308}'=>for d in [-0.09,0.09]{o.ops.push(line(vec![(mid+size*(d-0.02),y-bar),(mid+size*(d+0.02),y-bar)]));},_=>o.ops.push(line(vec![(mid-size*0.025,y-bar),(mid+size*0.025,y-bar)]))}o.up=o.up.max(up+tall+bar*2.0);}
        M::Matrix(v)=>{let cells:Vec<Vec<Laid>>=v.iter().map(|r|r.iter().map(|c|lay(p,c,size)).collect()).collect();let cols:Vec<f32>=(0..v[0].len()).map(|c|cells.iter().map(|r|r[c].w).fold(0.0,f32::max)).collect();let rows:Vec<(f32,f32)>=cells.iter().map(|r|(r.iter().map(|c|c.up).fold(0.0,f32::max),r.iter().map(|c|c.down).fold(0.0,f32::max))).collect();
            let gap=size*0.25;let total=rows.iter().map(|r|r.0+r.1).sum::<f32>()+gap*(rows.len()-1) as f32;let mut y=-total/2.0-size*AXIS;for (r,(up,down)) in cells.into_iter().zip(rows){let mut x=size*0.05;for (c,w) in r.into_iter().zip(&cols){let dx=x+(w-c.w)/2.0;o.put(c,dx,y+up);x+=w+size*0.55;}y+=up+down+gap;}o.w=cols.iter().sum::<f32>()+size*0.55*(cols.len()-1) as f32+size*0.1;}
    }o
}}
fn laid(e:&Equation,then:impl FnOnce(&Pen2,Laid))->io::Result<()>{let r=parse(&e.text)?;let mut px=objects::Pixels::new(8,8)?;unsafe{px.draw(|g|{let p=Pen2::new(g);let l=lay(&p,&r,e.size as f32*10.0);then(&p,l);})}}
/// An object for an equation, sized to fit it.
pub fn object(e:Equation)->io::Result<Object>{let mut size=(0.0,0.0);laid(&e,|_,l|size=(l.w+20.0,l.up+l.down+20.0))?;if size.0>31000.0||size.1>31000.0{return Err(bad("The equation is too large."));}Ok(Object::new(size.0.ceil().max(40.0) as i32,size.1.ceil().max(40.0) as i32,Kind::Equation(e)))}
pub unsafe fn paint(g:*mut GpGraphics,e:&Equation,w:f32,h:f32){unsafe{
    let Ok(r)=parse(&e.text) else{return};let p=Pen2::new(g);let l=lay(&p,&r,e.size as f32*10.0);let (nw,nh)=(l.w+20.0,l.up+l.down+20.0);let mut st=0;GdipSaveGraphics(g,&mut st);GdipScaleWorldTransform(g,w/nw,h/nh,MatrixOrderPrepend);GdipTranslateWorldTransform(g,10.0,l.up+10.0,MatrixOrderPrepend);
    GdipSetTextRenderingHint(g,TextRenderingHintAntiAlias);let b=objects::solid(0xff000000|e.color);
    for o in &l.ops{match o{
        Op::Text{x,y,size,tall,text,italic}=>{let w:Vec<u16>=text.encode_utf16().collect();p.font(*size,*italic,|f,asc|{let mut s=0;GdipSaveGraphics(g,&mut s);GdipTranslateWorldTransform(g,*x,*y,MatrixOrderPrepend);GdipScaleWorldTransform(g,1.0,*tall,MatrixOrderPrepend);let q=RectF{X:0.0,Y:-asc,Width:1e6,Height:1e6};GdipDrawString(g,w.as_ptr(),w.len() as i32,f,&q,p.sf,b.0);GdipRestoreGraphics(g,s);});}
        Op::Line(v,t)=>{let pen=objects::pen(0xff000000|e.color,*t);let q:Vec<PointF>=v.iter().map(|v|PointF{X:v.0,Y:v.1}).collect();GdipDrawLines(g,pen.0,q.as_ptr(),q.len() as i32);}
    }}GdipRestoreGraphics(g,st);let _=null::<u8>();
}}

// ---- Office Math
fn esc(s:&str)->String{crate::docx::esc(s)}
fn xml(r:&[M],e:&Equation,o:&mut String){for m in r{
    let row=|r:&[M]|{let mut s=String::new();xml(r,e,&mut s);s};let look=format!(r#"<w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Cambria Math"/>{}<w:sz w:val="{}"/></w:rPr>"#,if e.color==0{String::new()}else{format!(r#"<w:color w:val="{:06X}"/>"#,e.color)},e.size);let ctrl=format!("<m:ctrlPr>{look}</m:ctrlPr>");
    o.push_str(&match m{
        M::Text(t,up)=>format!(r#"<m:r>{}{look}<m:t xml:space="preserve">{}</m:t></m:r>"#,if !up{""}else if WORDS.contains(&t.as_str()){r#"<m:rPr><m:sty m:val="p"/></m:rPr>"#}else{"<m:rPr><m:nor/></m:rPr>"},esc(t)),
        M::Frac(a,b)=>format!("<m:f><m:fPr>{ctrl}</m:fPr><m:num>{}</m:num><m:den>{}</m:den></m:f>",row(a),row(b)),
        M::Script(a,Some(b),None) if matches!(&a[..],[M::Text(t,true)] if matches!(t.as_str(),"lim"|"min"|"max"))=>format!("<m:limLow><m:limLowPr>{ctrl}</m:limLowPr><m:e>{}</m:e><m:lim>{}</m:lim></m:limLow>",row(a),row(b)),
        M::Script(a,b,c)=>{let n=match (b,c){(Some(_),Some(_))=>"sSubSup",(Some(_),_)=>"sSub",_=>"sSup"};format!("<m:{n}><m:{n}Pr>{ctrl}</m:{n}Pr><m:e>{}</m:e>{}{}</m:{n}>",row(a),b.as_ref().map_or(String::new(),|b|format!("<m:sub>{}</m:sub>",row(b))),c.as_ref().map_or(String::new(),|c|format!("<m:sup>{}</m:sup>",row(c))))}
        M::Root(n,b)=>format!("<m:rad><m:radPr>{}{ctrl}</m:radPr><m:deg>{}</m:deg><m:e>{}</m:e></m:rad>",if n.is_none(){r#"<m:degHide m:val="1"/>"#}else{""},n.as_ref().map_or(String::new(),|n|row(n)),row(b)),
        M::Nary(c,a,b,x)=>format!(r#"<m:nary><m:naryPr><m:chr m:val="{c}"/><m:limLoc m:val="{}"/>{}{}{ctrl}</m:naryPr><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:nary>"#,if matches!(c,'∑'|'∏'){"undOvr"}else{"subSup"},if a.is_none(){r#"<m:subHide m:val="1"/>"#}else{""},if b.is_none(){r#"<m:supHide m:val="1"/>"#}else{""},a.as_ref().map_or(String::new(),|a|row(a)),b.as_ref().map_or(String::new(),|b|row(b)),row(x)),
        M::Fence(a,b,r)=>format!(r#"<m:d><m:dPr><m:begChr m:val="{a}"/><m:endChr m:val="{b}"/>{ctrl}</m:dPr><m:e>{}</m:e></m:d>"#,row(r)),
        M::Accent('\u{305}',r)=>format!(r#"<m:bar><m:barPr><m:pos m:val="top"/>{ctrl}</m:barPr><m:e>{}</m:e></m:bar>"#,row(r)),M::Accent(c,r)=>format!(r#"<m:acc><m:accPr><m:chr m:val="{c}"/>{ctrl}</m:accPr><m:e>{}</m:e></m:acc>"#,row(r)),
        M::Matrix(v)=>format!(r#"<m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val="{}"/><m:mcJc m:val="center"/></m:mcPr></m:mc></m:mcs>{ctrl}</m:mPr>{}</m:m>"#,v[0].len(),v.iter().map(|r|format!("<m:mr>{}</m:mr>",r.iter().map(|c|format!("<m:e>{}</m:e>",row(c))).collect::<String>())).collect::<String>())});
}}
pub fn write(e:&Equation)->String{let mut s=format!(r#"<m:oMath xmlns:m="{MATH}" xmlns:w="{W}">"#);if let Ok(r)=parse(&e.text){xml(&r,e,&mut s);}s.push_str("</m:oMath>");s}
pub fn is_math(n:Node)->bool{n.tag_name().namespace()==Some(MATH)&&matches!(n.tag_name().name(),"oMath"|"oMathPara")}
fn kid<'a,'i>(n:Node<'a,'i>,name:&str)->Option<Node<'a,'i>>{n.children().find(|c|c.has_tag_name((MATH,name)))}
fn val<'a>(p:Option<Node<'a,'a>>,name:&str)->Option<&'a str>{kid(p?,name)?.attribute((MATH,"val"))}
fn flag(p:Option<Node>,name:&str)->bool{p.and_then(|p|kid(p,name)).is_some_and(|n|!matches!(n.attribute((MATH,"val")),Some("0"|"off"|"false")))}
fn chars(t:&str,upright:bool,normal:bool,out:&mut Row)->io::Result<()>{
    if normal{if t.contains('"')||t.is_empty(){return Err(bad("math text"));}out.push(M::Text(t.into(),true));return Ok(());}let v:Vec<char>=t.chars().collect();let mut i=0;
    while i<v.len(){let c=v[i];let from=i;i+=1;if c.is_whitespace()||matches!(c,'\u{2061}'..='\u{2064}'){continue;}if c.is_ascii_digit(){while i<v.len()&&(v[i].is_ascii_digit()||v[i]=='.'&&v.get(i+1).is_some_and(|d|d.is_ascii_digit())){i+=1;}out.push(M::Text(v[from..i].iter().collect(),false));continue;}
        if c.is_ascii_alphabetic(){let mut j=i;while j<v.len()&&v[j].is_ascii_alphabetic(){j+=1;}let w:String=v[from..j].iter().collect();if WORDS.contains(&w.as_str())&&(upright||w.len()>2){out.push(M::Text(w,true));i=j;continue;}if upright{return Err(bad("upright letters"));}}
        out.push(M::Text(match c{'-'=>'−','*'=>'∗',c=>c}.into(),false));}Ok(())
}
/// Brackets typed as plain signs become pairs.
fn pair(r:Row)->io::Result<Row>{let mut stack:Vec<(char,char,Row)>=vec![];let mut now:Row=vec![];for m in r{if let M::Text(t,false)=&m{let c=t.chars().next().unwrap_or(' ');if let Some(p)=PAIRS.iter().find(|p|p.0==c&&c!='|'){stack.push((p.0,p.1,std::mem::take(&mut now)));continue;}if PAIRS.iter().any(|p|p.1==c&&c!='|'){let Some((a,b,mut before))=stack.pop().filter(|s|s.1==c) else{return Err(bad("brackets"))};before.push(M::Fence(a,b,std::mem::take(&mut now)));now=before;continue;}}now.push(m);}if stack.is_empty(){Ok(now)}else{Err(bad("brackets"))}}
fn read_row<'a>(n:Node<'a,'a>)->io::Result<Row>{
    let mut out=vec![];let need=|x:Node<'a,'a>,name:&str|kid(x,name).ok_or_else(||bad("math part")).and_then(read_row);
    for c in n.children().filter(|c|c.is_element()){if c.tag_name().namespace()!=Some(MATH){if matches!(c.tag_name().name(),"bookmarkStart"|"bookmarkEnd"|"proofErr"){continue;}return Err(bad("math content"));}let name=c.tag_name().name();if name.ends_with("Pr"){continue;}let pr=c.children().find(|k|k.is_element()&&k.tag_name().name()==format!("{name}Pr"));
        match name{
            "r"=>{let sty=val(kid(c,"rPr"),"sty");if matches!(sty,Some("b"|"bi"))||kid(c,"rPr").is_some_and(|p|["scr","lit","brk"].iter().any(|k|kid(p,k).is_some())){return Err(bad("math style"));}let nor=flag(kid(c,"rPr"),"nor");for t in c.children().filter(|t|t.is_element()&&!t.tag_name().name().ends_with("Pr")){if !t.has_tag_name((MATH,"t")){return Err(bad("math content"));}chars(t.text().unwrap_or(""),sty==Some("p"),nor,&mut out)?;}}
            "f"=>{if val(pr,"type").is_some_and(|t|t!="bar"){return Err(bad("fraction"));}out.push(M::Frac(need(c,"num")?,need(c,"den")?));}
            "sSup"=>out.push(M::Script(need(c,"e")?,None,Some(need(c,"sup")?))),"sSub"=>out.push(M::Script(need(c,"e")?,Some(need(c,"sub")?),None)),"sSubSup"=>out.push(M::Script(need(c,"e")?,Some(need(c,"sub")?),Some(need(c,"sup")?))),
            "limLow"=>{let e=need(c,"e")?;if !matches!(&e[..],[M::Text(t,true)] if matches!(t.as_str(),"lim"|"min"|"max")){return Err(bad("limit"));}out.push(M::Script(e,Some(need(c,"lim")?),None));}
            "func"=>{let e=need(c,"fName")?;out.extend(e);out.extend(need(c,"e")?);}
            "rad"=>out.push(M::Root(if flag(pr,"degHide"){None}else{Some(need(c,"deg")?).filter(|d|!d.is_empty())},need(c,"e")?)),
            "nary"=>{let chr=val(pr,"chr").and_then(|v|v.chars().next()).unwrap_or('∫');if !NARY.iter().any(|v|v.1==chr)||val(pr,"limLoc").is_some_and(|l|(l=="undOvr")!=matches!(chr,'∑'|'∏')){return Err(bad("operator"));}let part=|n:&str,h:&str|->io::Result<Option<Row>>{if flag(pr,h){return Ok(None);}Ok(kid(c,n).map(read_row).transpose()?.filter(|r|!r.is_empty()))};out.push(M::Nary(chr,part("sub","subHide")?,part("sup","supHide")?,need(c,"e")?));}
            "d"=>{let one=|n:&str,d:char|val(pr,n).map_or(Some(d),|v|v.chars().next());let (a,b)=(one("begChr",'('),one("endChr",')'));let (Some(a),Some(b))=(a,b) else{return Err(bad("brackets"))};if !PAIRS.contains(&(a,b))||c.children().filter(|k|k.has_tag_name((MATH,"e"))).count()!=1{return Err(bad("brackets"));}out.push(M::Fence(a,b,need(c,"e")?));}
            "bar"=>{if val(pr,"pos")!=Some("top"){return Err(bad("bar"));}out.push(M::Accent('\u{305}',need(c,"e")?));}
            "acc"=>{let chr=val(pr,"chr").and_then(|v|v.chars().next()).unwrap_or('\u{302}');if !ACCENTS.iter().any(|a|a.1==chr){return Err(bad("accent"));}out.push(M::Accent(chr,need(c,"e")?));}
            "m"=>{let rows=c.children().filter(|k|k.has_tag_name((MATH,"mr"))).map(|r|r.children().filter(|k|k.has_tag_name((MATH,"e"))).map(read_row).collect::<io::Result<Vec<_>>>()).collect::<io::Result<Vec<_>>>()?;if rows.is_empty()||rows[0].is_empty()||rows.iter().any(|r|r.len()!=rows[0].len()){return Err(bad("matrix"));}out.push(M::Matrix(rows));}
            _=>return Err(bad("math element"))
        }}
    pair(out)
}
/// An equation that can be edited here. Everything else is refused and stays as it is in the file.
pub fn read(n:Node)->io::Result<Equation>{
    // The reader needs one lifetime, so the part is read on its own.
    let doc=n.document().input_text();let part=if n.tag_name().name()=="oMathPara"{let mut v=n.children().filter(|c|c.has_tag_name((MATH,"oMath")));let a=v.next().ok_or_else(||bad("math"))?;if v.next().is_some(){return Err(bad("math"));}a}else{n};
    let open=part.document();let _=doc;let part=open.get_node(part.id()).ok_or_else(||bad("math"))?;
    let attr=|name:&str|{let mut v=part.descendants().filter(|d|d.has_tag_name((W,name))&&d.ancestors().any(|a|a.has_tag_name((MATH,"r")))).map(|d|d.attribute((W,"val")).unwrap_or("").to_owned());let a=v.next();if v.any(|b|Some(&b)!=a.as_ref()){Err(bad("mixed look"))}else{Ok(a)}};
    let size=attr("sz")?.and_then(|v|v.parse().ok()).unwrap_or(24u16).clamp(8,400);let color=attr("color")?.and_then(|v|u32::from_str_radix(&v,16).ok()).unwrap_or(0);if part.descendants().any(|d|d.has_tag_name((W,"b"))||d.has_tag_name((W,"highlight"))||d.has_tag_name((W,"ins"))||d.has_tag_name((W,"del"))){return Err(bad("math look"));}
    let r=read_row(part)?;let text=line(&r);if parse(&text)?!=r{return Err(bad("This equation cannot be written on one line."));}Ok(Equation{text,size,color})
}
/// Ready-made equations.
pub const SAMPLES:[(&str,&str);12]=[("Fraction","a/b"),("Power","x^2"),("Index","x_i"),("Square root","sqrt(x)"),("Root","root(3,x)"),("Sum","sum_(i=1)^n x_i"),("Integral","int_a^b f(x)dx"),("Limit","lim_(x->infinity) 1/x"),("Matrix","[matrix(a,b;c,d)]"),("Vector","vec(v)"),("Quadratic formula","x=(-b+-sqrt(b^2-4a c))/(2a)"),("Pythagoras","a^2+b^2=c^2")];
#[cfg(test)]mod tests{use super::*;
#[test]fn lines_and_office_math_agree(){
    for t in SAMPLES.iter().map(|v|v.1).chain(["e^(i pi)+1=0","sum_(k=0)^n (n/k)x^k","((a+b))/c","|x|<=1/2","sin(x)^2+cos(x)^2=1","\"speed\"=(Delta x)/(Delta t)","{a b}^2","hat(x)+bar(y z)+tilde(q)","int int x y","p i alpha","12 34.5","prod_(i=1)^3 {a_i+1}","root(n+1,(x+1)/2)","matrix(1,0,0;0,1,0;0,0,1)","oint_C F","1/2/3","x'=y,z"]){
        let r=parse(t).unwrap_or_else(|e|panic!("{t}: {e}"));let l=line(&r);assert_eq!(parse(&l).unwrap(),r,"{t} -> {l}");
        let e=Equation{text:t.into(),size:28,color:0x112233};let x=write(&e);let d=roxmltree::Document::parse(&x).unwrap();let back=read(d.root_element()).unwrap_or_else(|e|panic!("{t}: {e}: {x}"));assert_eq!(parse(&back.text).unwrap(),r,"{t} -> {}",back.text);assert_eq!((back.size,back.color),(28,0x112233));
        let o=object(e).unwrap();assert!(o.w>100&&o.h>150,"{t}");}
    if let Some(dir)=std::env::var_os("OFFICE_DUMP"){use crate::docx::*;let runs=SAMPLES.iter().map(|v|v.1).chain(["|x|<=1/2","\"speed\"=x","hat(x)+bar(y z)+tilde(q)","root(n+1,(x+1)/2)","oint_C F","prod_(i=1)^3 {a_i+1}"]).map(|t|Run{text:"\u{fffc}".into(),style:Style{image:Some(objects::image(object(Equation{text:t.into(),size:28,color:0x112233}).unwrap()).unwrap()),..Style::default()}}).collect();let d=Document{paragraphs:vec![Paragraph{runs,..Paragraph::default()}],..Document::default()};std::fs::write(std::path::PathBuf::from(dir).join("equations.docx"),encode_docx(&d).unwrap()).unwrap();}
    for t in ["","(a","a)","x^","/2","matrix(a,b;c)","_2","\\"]{assert!(parse(t).is_err(),"{t}");}
    if let Some(dir)=std::env::var_os("OFFICE_OBJECT_PREVIEW"){let mut p=objects::Pixels::new(1200,1000).unwrap();p.data.fill(255);unsafe{p.draw(|g|{for (i,t) in SAMPLES.iter().map(|v|v.1).chain(["e^(i pi)+1=0","|x|<=1/2","hat(x)+bar(y z)+tilde(q)+ddot(a)","root(n+1,(x+1)/2)","(1+1/n)^n","sin(x)^2/(1+1/(1+x))","oint_C F dr","[matrix(1,0,0;0,1,0;0,0,1)]"]).enumerate(){let o=object(Equation{text:t.into(),size:36,color:0}).unwrap();let mut s=0;GdipSaveGraphics(g,&mut s);GdipTranslateWorldTransform(g,20.0+(i%3) as f32*400.0,15.0+(i/3) as f32*140.0,MatrixOrderPrepend);objects::paint(g,&o,0.1);GdipRestoreGraphics(g,s);}}).unwrap();}std::fs::write(std::path::PathBuf::from(dir).join("equations.png"),p.png(false).unwrap()).unwrap();}
}}

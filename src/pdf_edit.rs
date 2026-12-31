//! Changing what is already on a PDF page: paragraphs, pictures, drawings, and blacking out.
use crate::{pdf::{Doc,Lexer,Obj,Out,Token},pdf_draw::{self as draw,Pen,Type},pdf_page::{self as page,Font,M,Page,Place,Thing,What}};
use std::{collections::{BTreeMap,BTreeSet,HashMap},ops::Range,sync::Arc};
/// How letters look. `own`: number of a font that the page already has.
#[derive(Clone,Debug,PartialEq)]pub struct Look{pub own:Option<usize>,pub new:Type,pub size:f64,pub fill:Vec<u8>,pub rgb:[f64;3],pub rise:f64,pub wide:f64,pub space:f64,pub under:bool,pub strike:bool,pub mode:i64}
impl Look{pub fn plain(t:Type,size:f64)->Self{Self{own:None,new:t,size,fill:b"0 g".to_vec(),rgb:[0.0;3],rise:0.0,wide:1.0,space:0.0,under:false,strike:false,mode:0}}
    pub fn colour(&mut self,c:[f64;3]){self.rgb=c;self.fill=format!("{} rg",draw::rgb(c)).into_bytes();}}
/// One letter as it was typed or found. `src`: its line and place in the page as it was.
#[derive(Clone,Debug,PartialEq)]pub struct Ch{pub t:String,pub code:Option<u32>,pub look:u16,src:Option<(usize,usize)>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Side{Left,Center,Right,Both}
/// A line of the block: letters, start, and the place before each letter.
#[derive(Clone,Debug)]pub struct Row{pub r:Range<usize>,pub x:f64,pub y:f64,pub pos:Vec<f64>,kept:Option<usize>,pub down:f64,pub up:f64}
#[derive(Clone)]struct Old{glyphs:Vec<Option<usize>>,rules:Vec<usize>,x:f64,y:f64,len:f64,pos:Vec<f64>,count:usize}
/// A paragraph that is being written in. Lengths count along the text, from its first base line.
#[derive(Clone)]pub struct Block{pub page:u32,path:Vec<String>,/// From the block to the page.
    pub m:M,pub chars:Vec<Ch>,pub looks:Vec<Look>,pub rows:Vec<Row>,pub side:Side,pub width:f64,pub lead:f64,pub x0:f64,/// Indent of the first line.
    pub first:f64,fonts:Vec<Font>,old:Vec<Old>,p:Option<Arc<Page>>,/// Everything is written anew: it was moved or aligned otherwise.
    whole:bool,pub changed:bool}
fn quiet(t:&str)->bool{t.trim().is_empty()}
/// Lines that belong together as one paragraph.
pub fn blocks(p:&Page)->Vec<Vec<usize>>{let mut o:Vec<Vec<usize>>=vec![];let mut room:Vec<f64>=vec![];let path=|l:usize|&p.runs[p.glyphs[p.lines[l].glyphs[0]].run].place.path;let mark=|l:usize|{let t=p.line_text(&p.lines[l]);let t=t.trim_start();let mut c=t.chars();match c.next(){Some('•'|'◦'|'▪'|'■'|'●'|'○'|'–'|'·'|'‣'|'\u{f0b7}'|'\u{f0a7}')=>true,Some(x) if x.is_ascii_digit()=>{let r:String=t.chars().skip_while(|c|c.is_ascii_digit()).take(2).collect();r.starts_with(". ")||r.starts_with(") ")}_=>false}};
    for i in 0..p.lines.len(){let b=&p.lines[i];if let Some(g)=o.last_mut(){let a=&p.lines[*g.last().unwrap()];let f=&p.lines[g[0]];let same=(a.dir.0-b.dir.0).abs()+(a.dir.1-b.dir.1).abs()<0.01&&(a.size/b.size-1.0).abs()<0.12&&path(i)==path(g[0]);let (vx,vy)=(b.x-a.x,b.y-a.y);let along=vx*a.dir.0+vy*a.dir.1;let down=vx*a.dir.1-vy*a.dir.0;
            let near=down>0.7*a.size&&down<1.75*a.size&&room.last().is_none_or(|r|(down/r-1.0).abs()<0.12);let wide=g.iter().map(|k|p.lines[*k].len).fold(0.0,f64::max);let from=|l:&page::Line|(l.x-f.x)*f.dir.0+(l.y-f.y)*f.dir.1;let mid=|l:&page::Line|from(l)+l.len/2.0;let left=if g.len()>1{(from(b)-from(&p.lines[g[1]])).abs()<0.25*b.size}else{along.abs()<2.6*b.size};let centre=(mid(a)-mid(b)).abs()<0.3*b.size;let right=(from(a)+a.len-from(b)-b.len).abs()<0.2*b.size;
            // A short line ends its paragraph.
            let ends=!centre&&!right&&g.len()>1&&a.len<wide*0.75&&b.len>a.len&&{let t=p.line_text(a);t.trim_end().ends_with(['.',':','!','?'])};
            if same&&near&&(left||centre||right)&&!ends&&!mark(i){room.push(down);g.push(i);continue;}}
        o.push(vec![i]);room.clear();}o}
impl Block{
    /// Open the paragraph made of these lines.
    pub fn open(d:&Doc,num:u32,p:&Arc<Page>,lines:&[usize])->Out<Self>{
        let f=&p.lines[*lines.first().ok_or("There is no text here.")?];let run=|l:&page::Line|&p.runs[p.glyphs[l.glyphs[0]].run];if lines.iter().any(|l|p.lines[*l].glyphs.iter().any(|g|p.fonts[p.runs[p.glyphs[*g].run].font].vertical)){return Err("Text that runs from top to bottom cannot be edited yet.".into());}
        let m=[f.dir.0,f.dir.1,-f.dir.1,f.dir.0,f.x,f.y];let back=page::invert(&m).ok_or("This text cannot be edited.")?;let mut b=Self{page:num,path:run(f).place.path.clone(),m,chars:vec![],looks:vec![],rows:vec![],side:Side::Left,width:0.0,lead:0.0,x0:0.0,first:0.0,fonts:p.fonts.clone(),old:vec![],p:Some(p.clone()),whole:false,changed:false};
        for (k,li) in lines.iter().enumerate(){let l=&p.lines[*li];let (x,y)=page::to(&back,l.x,l.y);let from=b.chars.len();let mut o=Old{glyphs:vec![],rules:vec![],x,y,len:l.len,pos:vec![],count:0};
            // Underlines are drawings of their own in a PDF.
            for (i,t) in p.things.iter().enumerate(){if let What::Path{simple:true,..}=t.what&&t.place.path==b.path{let r=page::bounds(&page::corners(&back,t.rect).map(|p|p));let h=r[3]-r[1];let mid=(r[1]+r[3])/2.0-y;if h<0.14*l.size&&r[2]-r[0]>0.3*l.size&&r[0]>=x-0.3*l.size&&r[2]<=x+l.len+0.3*l.size&&(mid> -0.3*l.size&&mid<0.02*l.size||mid>0.18*l.size&&mid<0.42*l.size){o.rules.push(i);}}}
            let letters=p.letters(l);let mut last=0.0;for (g,t) in &letters{let (look,code,at,w)=match g{Some(g)=>{let q=&p.glyphs[*g];let r=&p.runs[q.run];let (gx,_)=page::to(&back,q.x,q.y);let w=(q.dx*m[0]+q.dy*m[1]).abs();let k=q.ux.hypot(q.uy)/r.size.abs().max(1e-6);let across={let s=(r.tm[0]*r.ctm[0]+r.tm[1]*r.ctm[2]).hypot(r.tm[0]*r.ctm[1]+r.tm[1]*r.ctm[3]);s/k.max(1e-9)};let (_,gy)=page::to(&back,q.x,q.y);
                    let mid=gx+w/2.0;let ruled=|low:bool|o.rules.iter().any(|i|{let c=page::bounds(&page::corners(&back,p.things[*i].rect));let m=(c[1]+c[3])/2.0-y;(m<0.1*l.size)==low&&mid>=c[0]&&mid<=c[2]});let f=&p.fonts[r.font];
                    let look=Look{own:Some(r.font),new:Type{family:f.face().into(),bold:f.bold,italic:f.italic},size:r.size.abs()*k,fill:r.fill.clone(),rgb:r.rgb,rise:gy-y,wide:across*r.tz,space:r.tc*k,under:ruled(true),strike:ruled(false),mode:r.tr};
                    let same=|a:&Look|a.own==look.own&&(a.size-look.size).abs()<0.01*look.size&&a.fill==look.fill&&(a.rise-look.rise).abs()<0.02*look.size&&(a.wide-look.wide).abs()<0.01&&(a.space-look.space).abs()<0.01*look.size&&a.under==look.under&&a.strike==look.strike&&a.mode==look.mode;let i=b.looks.iter().position(same).unwrap_or_else(||{b.looks.push(look);b.looks.len()-1});(i as u16,Some(q.code),gx-x,w)}None=>(b.chars.last().map_or(0,|c|c.look),None,last,0.0)};
                last=at+w;o.pos.push(at);o.glyphs.push(*g);b.chars.push(Ch{t:t.clone(),code,look,src:Some((k,o.glyphs.len()-1))});}
            o.pos.push(l.len);o.count=o.glyphs.len();
            // Between two lines stands a space, unless a word is divided there.
            let mut end=b.chars.len();if k+1<lines.len(){let t:&str=b.chars.last().map_or("",|c|&c.t);let cjk=t.chars().last().is_some_and(|c|matches!(c as u32,0x2e80..=0x9fff|0xf900..=0xfaff|0xff00..=0xffef));if !t.ends_with([' ','\u{a0}'])&&!cjk&&!t.ends_with('-'){let look=b.chars[end-1].look;b.chars.push(Ch{t:" ".into(),code:None,look,src:Some((k,o.count))});o.pos.push(l.len);o.count+=1;end+=1;}}
            b.rows.push(Row{r:from..end,x,y,pos:o.pos.clone(),kept:Some(k),down:l.down,up:l.up});b.old.push(o);}
        // Shape of the paragraph.
        let l:Vec<(f64,f64)>=b.old.iter().map(|o|(o.x,o.x+o.len)).collect();let s=f.size;let n=l.len();let spread=|v:&mut dyn Iterator<Item=f64>|{let v:Vec<f64>=v.collect();v.iter().fold(f64::MIN,|a,b|a.max(*b))-v.iter().fold(f64::MAX,|a,b|a.min(*b))};let left=n<2||spread(&mut l[1..].iter().map(|x|x.0))<0.2*s;let right=n>1&&spread(&mut l[..n-1].iter().map(|x|x.1))<0.15*s;let centre=n>1&&spread(&mut l.iter().map(|x|x.0+x.1))<0.6*s;
        let full=spread(&mut l.iter().map(|x|x.0))<0.2*s;b.side=if left&&right&&n>2{Side::Both}else if centre&&!full{Side::Center}else if left{Side::Left}else if spread(&mut l.iter().map(|x|x.1))<0.2*s{Side::Right}else{Side::Left};
        b.x0=if n>1{l[1..].iter().map(|x|x.0).fold(f64::MAX,f64::min)}else{0.0};if matches!(b.side,Side::Center|Side::Right){b.x0=l.iter().map(|x|x.0).fold(f64::MAX,f64::min);}b.first=if matches!(b.side,Side::Left|Side::Both){-b.x0}else{0.0};b.width=l.iter().map(|x|x.1).fold(f64::MIN,f64::max)-b.x0;b.lead=if n>1{(b.old[0].y-b.old[n-1].y)/(n-1) as f64}else{f.size*1.2};
        // A single line may grow up to the edge of the page.
        if n==1{let (r,_)=d.frame(num);let ends=page::corners(&back,r);let edge=page::bounds(&ends);let (a,z)=(edge[0],edge[2]);if ((f.len/2.0)-(a+z)/2.0).abs()<2.0&&f.len<0.8*(z-a){b.side=Side::Center;let w=(z-a)*0.9;b.x0=f.len/2.0-w/2.0;b.width=w;b.first=0.0;}else{b.width=(z-18.0-b.x0).max(f.len+0.5);}}
        b.width+=0.05;Ok(b)
    }
    /// An empty place for new text; `width` 0: as wide as the text.
    pub fn new(num:u32,m:M,width:f64,look:Look)->Self{let lead=look.size*1.2;let mut b=Self{page:num,path:vec![],m,chars:vec![],looks:vec![look],rows:vec![],side:Side::Left,width,lead,x0:0.0,first:0.0,fonts:vec![],old:vec![],p:None,whole:true,changed:false};b.lay();b}
    pub fn is_new(&self)->bool{self.p.is_none()}
    pub fn text(&self)->String{self.chars.iter().map(|c|&*c.t).collect()}
    /// What the letter is drawn with: a code of the font of the page, or a font of Windows.
    fn code(&self,c:&Ch)->Option<u32>{let own=self.looks[c.look as usize].own?;if let Some(k)=c.code{return Some(k);}let mut i=c.t.chars();match (i.next(),i.next()){(Some(x),None)=>self.fonts[own].code(x),_=>None}}
    fn width_of(&self,r:Range<usize>)->Vec<f64>{let mut o=Vec::with_capacity(r.len());let mut i=r.start;while i<r.end{let c=&self.chars[i];let l=&self.looks[c.look as usize];if c.t=="\n"{o.push(0.0);i+=1;continue;}if let Some(k)=self.code(c){let f=&self.fonts[l.own.unwrap()];o.push((f.width(k)*l.size+l.space)*l.wide);i+=1;continue;}
            // Words in a font of Windows are measured in one piece.
            let e=self.piece(i,r.end);let t:String=self.chars[i..e].iter().map(|c|&*c.t).collect();let d=draw::lay(&t,&l.new);let mut at=0;for c in &self.chars[i..e]{let n=c.t.chars().count();let w=(d.carets.get(at+n).copied().unwrap_or(d.w)-d.carets.get(at).copied().unwrap_or(d.w)).abs();o.push((w*l.size+l.space)*l.wide);at+=n;}i=e;}o}
    /// Letters from `i` that are drawn together with a font of Windows.
    fn piece(&self,i:usize,end:usize)->usize{let l=self.chars[i].look;let mut e=i+1;while e<end&&self.chars[e].look==l&&self.chars[e].t!="\n"&&self.code(&self.chars[e]).is_none(){e+=1;}e}
    /// Put the letters into lines again. Lines that did not change stay as they are in the file.
    pub fn lay(&mut self){
        let n=self.chars.len();let mut rows:Vec<Row>=vec![];let mut i=0;let kept=|s:&Self,i:usize|->Option<usize>{let (k,0)=s.chars.get(i)?.src? else{return None};let o=&s.old[k];if s.whole||i+o.count>s.chars.len(){return None;}
            // The end of the line must be where it was: the next letter begins the next line, or everything ends.
            if !(0..o.count).all(|j|s.chars[i+j].src==Some((k,j))){return None;}let next=s.chars.get(i+o.count).map(|c|c.src);match next{None=>(k+1==s.old.len()).then_some(k),Some(x)=>(x==Some((k+1,0))||s.chars[i+o.count].t=="\n").then_some(k)}};
        let wide=self.width_of(0..n);let mut y=self.old.first().map_or(0.0,|o|o.y);let mut fresh=true;
        while i<n||rows.is_empty()||self.chars[n-1].t=="\n"&&i==n{
            if let Some(k)=kept(self,i)&&(rows.is_empty()&&k==0||rows.last().is_some_and(|r|(self.old[k].y-(r.y-self.lead)).abs()<0.12*self.lead||r.kept==Some(k.wrapping_sub(1)))){let o=&self.old[k];let mut e=i+o.count;let mut pos=o.pos.clone();if self.chars.get(e).is_some_and(|c|c.t=="\n"){e+=1;pos.push(o.len);fresh=true;}else{fresh=false;}let down=self.p.as_ref().map_or(0.0,|_|-0.22*self.lead);rows.push(Row{r:i..e,x:o.x,y:o.y,pos,kept:Some(k),down,up:0.75*self.lead});y=o.y-self.lead;i=e;continue;}
            let indent=if fresh{self.first}else{0.0};let room=if self.width<=0.0{f64::MAX}else{(self.width-indent).max(1.0)};let mut x=0.0;let mut can=None;let mut e=i;let mut hard=false;while e<n{let c=&self.chars[e];if c.t=="\n"{e+=1;hard=true;break;}let blank=quiet(&c.t)&&!c.t.is_empty();if !blank&&x+wide[e]>room+0.01{e=can.unwrap_or(e.max(i+1));break;}x+=wide[e];e+=1;let cjk=c.t.chars().any(|c|matches!(c as u32,0x2e80..=0x9fff|0xac00..=0xd7af));if blank||c.t=="-"||cjk{can=Some(e);}}
            let mut tail=e;while tail>i&&(quiet(&self.chars[tail-1].t)){tail-=1;}let w:f64=wide[i..tail].iter().sum();let size=self.chars[i..e].iter().map(|c|self.looks[c.look as usize].size).fold(0.0,f64::max);let size=if size>0.0{size}else{self.chars.get(i.saturating_sub(1)).or(self.chars.last()).map_or(self.looks[0].size,|c|self.looks[c.look as usize].size)};
            let free=if room==f64::MAX{0.0}else{room-w};let gaps=(i..tail).filter(|k|quiet(&self.chars[*k].t)&&!self.chars[*k].t.is_empty()).count();let gap=if self.side==Side::Both&&e<n&&!hard&&gaps>0{free/gaps as f64}else{0.0};let start=self.x0+indent+match self.side{Side::Center=>free/2.0,Side::Right=>free,_=>0.0};
            let rtl=self.chars[i..e].iter().flat_map(|c|c.t.chars()).find(|c|c.is_alphabetic()).is_some_and(crate::pdf_text::rtl);let mut pos=vec![];let mut at=0.0;for k in i..e{pos.push(at);at+=wide[k]+if k<tail&&quiet(&self.chars[k].t)&&!self.chars[k].t.is_empty(){gap}else{0.0};}pos.push(at);if rtl{let start=self.visual(i..e,&wide);pos=start;}
            rows.push(Row{r:i..e,x:start,y,pos,kept:None,down:-0.25*size,up:0.85*size});y-=self.lead.max(0.1);fresh=hard;if e==n&&!hard{break;}i=e;if i==n&&hard{let size=self.looks[self.chars[n-1].look as usize].size;rows.push(Row{r:n..n,x:self.x0+self.first,y,pos:vec![0.0],kept:None,down:-0.25*size,up:0.85*size});break;}
        }
        self.rows=rows;
    }
    /// Places before the letters in a line that runs from right to left.
    fn visual(&self,r:Range<usize>,wide:&[f64])->Vec<f64>{let mut pos=vec![0.0;r.len()+1];let all:f64=wide[r.clone()].iter().sum();let mut right=all;let mut i=r.start;while i<r.end{let e=self.piece(i,r.end);let w:f64=wide[i..e].iter().sum();let l=&self.looks[self.chars[i].look as usize];let t:String=self.chars[i..e].iter().map(|c|&*c.t).collect();let d=draw::lay(&t,&l.new);let mut at=0;for k in i..e{pos[k-r.start]=right-w+d.carets.get(at).copied().unwrap_or(0.0)*l.size*l.wide;at+=self.chars[k].t.chars().count();}right-=w;i=e;}pos[r.len()]=0.0;pos}
    /// Replace letters. The new ones look like their neighbour, or as told.
    pub fn replace(&mut self,r:Range<usize>,t:&str,look:Option<u16>)->usize{let look=look.unwrap_or_else(||if r.start>0&&self.chars[r.start-1].t!="\n"{self.chars[r.start-1].look}else{self.chars.get(r.end.max(r.start)).or(self.chars.get(r.start)).or(self.chars.last()).map_or(0,|c|c.look)});let new:Vec<Ch>=t.replace("\r\n","\n").replace('\r',"\n").replace('\t',"    ").chars().filter(|c|*c=='\n'||*c>=' ').map(|c|Ch{t:c.to_string(),code:None,look,src:None}).collect();let n=new.len();self.chars.splice(r.clone(),new);self.changed=true;self.lay();r.start+n}
    /// Give letters another look.
    pub fn restyle(&mut self,r:Range<usize>,f:&dyn Fn(&mut Look)){let mut map:HashMap<u16,u16>=HashMap::new();for i in r{let old=self.chars[i].look;let id=*map.entry(old).or_insert_with(||{let mut l=self.looks[old as usize].clone();f(&mut l);self.looks.iter().position(|x|*x==l).unwrap_or_else(||{self.looks.push(l);self.looks.len()-1}) as u16});if id!=old{let own=self.looks[id as usize].own==self.looks[old as usize].own;let c=&mut self.chars[i];c.look=id;if !own{c.code=None;}if let Some(o)=c.src{c.src=None;let _=o;}}}self.changed=true;self.lay();}
    pub fn look_for(&mut self,l:Look)->u16{self.looks.iter().position(|x|*x==l).unwrap_or_else(||{self.looks.push(l);self.looks.len()-1}) as u16}
    pub fn align(&mut self,s:Side){if self.side!=s{if self.width<=0.0{self.width=self.rows.iter().map(|r|r.pos.iter().fold(0.0f64,|a,b|a.max(*b))).fold(0.0,f64::max);}self.side=s;self.whole=true;self.changed=true;self.lay();}}
    /// A new place on the page.
    pub fn shift(&mut self,dx:f64,dy:f64){self.m[4]+=dx;self.m[5]+=dy;self.changed=true;if !self.whole{self.whole=true;let rows=std::mem::take(&mut self.rows);self.rows=rows.into_iter().map(|r|Row{kept:None,..r}).collect();}}
    /// Another width of its lines.
    pub fn resize(&mut self,from:f64,width:f64){self.x0=from;self.width=width.max(4.0);self.whole=true;self.changed=true;if self.old.len()<2{self.first=0.0;}self.lay();}
    /// The frame around the text, in the units of the block.
    pub fn frame(&self)->[f64;4]{let mut r=[self.x0,f64::MAX,self.x0,f64::MIN];for w in &self.rows{let e=w.pos.iter().fold(0.0f64,|a,b|a.max(*b));r[0]=r[0].min(w.x);r[2]=r[2].max(w.x+e);r[1]=r[1].min(w.y+w.down);r[3]=r[3].max(w.y+w.up);}if self.width>0.0&&(self.old.len()!=1||self.whole){r[2]=r[2].max(self.x0+self.width);}r}
    /// Cursor: line, place along it.
    pub fn caret(&self,at:usize)->(usize,f64){let i=self.rows.iter().position(|r|at<r.r.end||at==r.r.end&&(r.r.is_empty()||at==self.chars.len()&&self.chars[at-1].t!="\n")).unwrap_or(self.rows.len()-1);let r=&self.rows[i];(i,r.x+r.pos.get(at.saturating_sub(r.r.start)).or(r.pos.last()).copied().unwrap_or(0.0))}
    pub fn hit(&self,x:f64,y:f64)->usize{let i=(0..self.rows.len()).min_by(|a,b|{let d=|i:usize|{let r=&self.rows[i];(r.y+(r.up+r.down)/2.0-y).abs()};d(*a).total_cmp(&d(*b))}).unwrap_or(0);let r=&self.rows[i];let end=if i+1<self.rows.len()&&!r.r.is_empty(){r.r.end-1}else{r.r.end};(r.r.start..=end).min_by(|a,b|{let d=|k:usize|(r.x+r.pos[(k-r.r.start).min(r.pos.len()-1)]-x).abs();d(*a).total_cmp(&d(*b))}).unwrap_or(r.r.start)}
    /// Write the block into the page. The old letters go, everything else stays.
    pub fn write(&self,d:&mut Doc)->Out{
        let mut pen=Pen::default();let mut needs:Vec<(&'static str,String,Obj)>=vec![];
        for r in self.rows.iter().filter(|r|r.kept.is_none()||self.whole){let mut stop=r.r.end;while stop>r.r.start&&{let t=&self.chars[stop-1].t;quiet(t)&&!t.is_empty()}{stop-=1;}let mut i=r.r.start;while i<stop{let c=&self.chars[i];if c.t=="\n"{i+=1;continue;}let l=self.looks[c.look as usize].clone();let from=i;let at=|k:usize|r.pos[k-r.r.start];let own=self.code(c);
                let place=|x:f64|page::mul(&[1.0,0.0,0.0,1.0,r.x+x,r.y+l.rise],&self.m);let x0;let x1;
                if own.is_some(){let f=&self.fonts[l.own.unwrap()];let name=match &f.object{Obj::Ref(n)=>format!("RO{n}"),_=>format!("RO0x{}",l.own.unwrap())};if !needs.iter().any(|x|x.1==name){needs.push(("Font",name.clone(),f.object.clone()));}
                    let mut e=i;let mut order=vec![];while e<stop&&self.chars[e].look==c.look&&let Some(k)=self.code(&self.chars[e]){if self.chars[e].t=="\n"{break;}order.push((at(e),k));e+=1;}order.sort_by(|a,b|a.0.total_cmp(&b.0));let start=order[0].0;let s=if l.size>0.0{l.size}else{1.0};
                    let mut t=format!("BT /{name} {} Tf {} Tz {} Tr {} Tm [<",draw::n(s),draw::n(l.wide*100.0),l.mode.clamp(0,7),draw::matrix(&place(start)));for (j,(x,k)) in order.iter().enumerate(){for b in f.bytes(*k){t+=&format!("{b:02X}");}if let Some((next,_))=order.get(j+1){let gap=(f.width(*k)-(next-x)/l.wide/s)*1000.0;if gap.abs()>=0.5{t+=&format!("> {gap:.1} <");}}}t+=">] TJ ET";
                    pen.out.extend(&l.fill);pen.put("");pen.put(&t);x0=start;let lk=*order.last().unwrap();x1=lk.0+f.width(lk.1)*s*l.wide;i=e;}
                else if quiet(&c.t)&&self.piece(i,stop)==i+1{x0=at(i);x1=x0+self.width_of(i..i+1)[0];i+=1;}
                else{let e=self.piece(i,stop);let mut t:String=self.chars[i..e].iter().map(|c|&*c.t).collect();let mut upto=e;while upto>i+1&&quiet(&self.chars[upto-1].t){upto-=1;}if upto<e{t=self.chars[i..upto].iter().map(|c|&*c.t).collect();}let laid=draw::lay(&t,&l.new);let left=(i..upto).map(&at).fold(f64::MAX,f64::min);let rtl=t.chars().any(crate::pdf_text::rtl);
                    // Widened spaces shift what follows them.
                    let mut natural=vec![];let mut k=0;for c in &self.chars[i..upto]{let n=c.t.chars().count();for _ in 0..n{natural.push((laid.carets.get(k).copied().unwrap_or(0.0)*l.size,at(i+natural.len().min(upto-i-1))));}k+=n;}let shift=move|n:usize|natural.get(n).map_or(0.0,|(a,b)|(b-left)/l.wide-a);let mut m=place(if rtl{let w:f64=(i..upto).map(&at).fold(f64::MIN,f64::max);let _=w;r.pos[i-r.r.start..upto-r.r.start].iter().fold(f64::MAX,|a,b|a.min(*b))}else{left});if rtl{let min=laid.carets[..t.chars().count()].iter().fold(f64::MAX,|a,b|a.min(*b));m=page::mul(&[1.0,0.0,0.0,1.0,-min*l.size*l.wide,0.0],&m);}
                    let wide=pen.text(d,&t,&l.new,l.size,&m,&l.fill,l.wide,if rtl{None}else{Some(&shift)});x0=left;x1=if rtl{left+wide}else{at(upto-1)+self.width_of(upto-1..upto)[0]};i=e;}
                if (l.under||l.strike)&&x1>x0{for y in [(l.under,-0.12),(l.strike,0.28)]{if y.0{let m=place(x0);pen.out.extend(&l.fill);pen.put(&format!(" q {} cm 0 {} {} {} re f Q",draw::matrix(&m),draw::n(y.1*l.size),draw::n(x1-x0),draw::n(0.06*l.size)));}}}
                if i==from{i+=1;}}}
        needs.extend(pen.finish(d)?);
        let Some(p)=&self.p else{pen.needs=needs;return pen.onto(d,self.page,false);};
        // Which letters of the page go: those of all lines that are not kept.
        let mut kept:BTreeSet<usize>=BTreeSet::new();if !self.whole{for r in &self.rows{if let Some(k)=r.kept{kept.insert(k);}}}
        let mut gone:BTreeSet<usize>=BTreeSet::new();let mut things:Vec<usize>=vec![];for (k,o) in self.old.iter().enumerate(){if !kept.contains(&k){gone.extend(o.glyphs.iter().flatten());things.extend(&o.rules);}}
        if gone.is_empty()&&pen.out.is_empty(){return Ok(());}twins(p,&mut gone);let last=gone.iter().map(|g|p.glyphs[*g].run).max();let mut cuts=strip(p,&gone);for t in things{cuts.push((p.things[t].place.clone(),b"n".to_vec()));}
        let Some(run)=last.map(|r|&p.runs[r]) else{pen.needs=needs;return pen.onto(d,self.page,false);};let back=page::invert(&run.ctm).unwrap_or(page::ONE);let mut add=format!("\nq {} cm\n",draw::matrix(&back)).into_bytes();add.extend(&pen.out);add.extend(b"Q\n");cuts.push((Place{path:self.path.clone(),at:run.end..run.end},add));patch(d,self.page,cuts,&needs)
    }
}
/// Letters drawn a second time at the same place.
fn twins(p:&Page,gone:&mut BTreeSet<usize>){let key=|g:&page::Glyph|(g.code,(g.x*2.0).round() as i64,(g.y*2.0).round() as i64);let known:BTreeSet<_>=gone.iter().flat_map(|i|{let k=key(&p.glyphs[*i]);(-1..=1).flat_map(move|a|(-1..=1).map(move|b|(k.0,k.1+a,k.2+b)))}).collect();let more:Vec<usize>=p.glyphs.iter().enumerate().filter(|(i,g)|!gone.contains(i)&&known.contains(&key(g))).map(|x|x.0).collect();gone.extend(more);}
/// Show instructions without some of their letters; what follows stays at its place.
fn strip(p:&Page,gone:&BTreeSet<usize>)->Vec<(Place,Vec<u8>)>{let runs:BTreeSet<usize>=gone.iter().map(|g|p.glyphs[*g].run).collect();runs.into_iter().map(|i|{let r=&p.runs[i];let f=&p.fonts[r.font];let k=1000.0/(r.size*if f.vertical{1.0}else{r.tz});let k=if k.is_finite(){k}else{0.0};let mut s=String::new();if let Some((w,c))=r.sets{s+=&format!("{} Tw {} Tc ",draw::n(w),draw::n(c));}if r.next{s+="T* ";}s+="[";let mut at=0.0;for g in r.glyphs.clone().filter(|g|!gone.contains(g)){let q=&p.glyphs[g];let gap=q.at-at;if gap.abs()>1e-6{s+=&format!("{} ",draw::n(-gap*k));}s+="<";for b in f.bytes_as(q.code,&r.place){s+=&format!("{b:02X}");}s+=">";at=q.at+q.w;}let rest=r.advance-at;if rest.abs()>1e-6{s+=&draw::n(-rest*k);}s+="] TJ";(r.place.clone(),s.into_bytes())}).collect()}
/// Replace instructions in a page and in the groups on it, and add resources where new ones are used.
pub fn patch(d:&mut Doc,num:u32,cuts:Vec<(Place,Vec<u8>)>,needs:&[(&'static str,String,Obj)])->Out{let mut by:BTreeMap<Vec<String>,Vec<(Range<usize>,Vec<u8>)>>=BTreeMap::new();for (p,b) in cuts{by.entry(p.path).or_default().push((p.at,b));}
    for (path,mut l) in by{l.sort_by_key(|x|(x.0.start,x.0.end));let form=if path.is_empty(){None}else{Some(own_group(d,num,&path)?)};let old=match form{None=>d.content(num),Some(f)=>match d.object(f){Obj::Stream(s)=>d.unpack(&s),_=>vec![]}};let mut o=Vec::with_capacity(old.len()+200);let mut at=0;for (r,b) in l{if r.start<at||r.end>old.len(){if r.start<at&&!r.is_empty(){continue;}return Err("The page changed in the meantime.".into());}o.extend(&old[at..r.start]);o.push(b' ');o.extend(&b);o.push(b' ');at=r.end;}o.extend(&old[at..]);
        draw::add_resources(d,num,form,needs);match form{None=>d.set_content(num,&o),Some(f)=>{let Obj::Stream(s)=d.object(f) else{return Err("A group of the page is damaged.".into())};d.put(f,draw::packed(s.dict.clone(),&o));d.touch(num);}}}Ok(())}
/// A copy of a group for this page alone.
fn own_group(d:&mut Doc,num:u32,path:&[String])->Out<u32>{let mut res=Obj::Dict(Arc::new(d.resources(num)));let mut parent:Option<u32>=None;for n in path{let o=d.at(&d.at(&res,"XObject"),n);let Obj::Stream(_)=&o else{return Err("A group of the page is damaged.".into())};let id=d.add(o.clone());draw::add_resources(d,num,parent,&[("XObject",n.clone(),Obj::Ref(id))]);let r=d.at(&o,"Resources");if !r.is_null(){res=r;}parent=Some(id);}parent.ok_or("A group of the page is damaged.".into())}

// ---- pictures and drawings
/// Move, turn or stretch a picture or drawing: `a` is applied to the page.
pub fn transform(d:&mut Doc,num:u32,t:&Thing,a:&M)->Out{let back=page::invert(&t.m).ok_or("This object cannot be changed.")?;let m=page::mul(&page::mul(&t.m,a),&back);let old=source(d,num,&t.place)?;let new=page::bounds(&page::corners(a,t.rect));
    // What would leave the frame it is cut to is drawn on top instead.
    let cut=t.clip.is_some_and(|c|new[0]<c[0]-0.5||new[1]<c[1]-0.5||new[2]>c[2]+0.5||new[3]>c[3]+0.5);if cut&&t.place.path.is_empty()&&matches!(t.what,What::Image{..}){let m=page::mul(&t.m,a);patch(d,num,vec![(t.place.clone(),vec![])],&[])?;let mut p=Pen::default();p.put(&format!("{} cm",draw::matrix(&m)));p.out.extend(&old);return p.onto(d,num,false);}
    let mut b=format!("q {} cm ",draw::matrix(&m)).into_bytes();b.extend(&old);b.extend(b" Q");patch(d,num,vec![(t.place.clone(),b)],&[])}
fn source(d:&Doc,num:u32,p:&Place)->Out<Vec<u8>>{let b=if p.path.is_empty(){d.content(num)}else{let mut res=d.page_entry(num,"Resources");let mut b=vec![];for n in &p.path{let o=d.at(&d.at(&res,"XObject"),n);if let Obj::Stream(s)=&o{b=d.unpack(s);}let r=d.at(&o,"Resources");if !r.is_null(){res=r;}}b};b.get(p.at.clone()).map(|b|b.to_vec()).ok_or("The page changed in the meantime.".into())}
pub fn delete(d:&mut Doc,num:u32,l:&[&Thing])->Out{patch(d,num,l.iter().map(|t|(t.place.clone(),b"n".iter().filter(|_|matches!(t.what,What::Path{..})).copied().collect())).collect(),&[])}
/// Other colours for a drawing.
pub fn recolour(d:&mut Doc,num:u32,t:&Thing,fill:Option<[f64;3]>,line:Option<[f64;3]>)->Out{let old=source(d,num,&t.place)?;let mut b=b"q ".to_vec();if let Some(c)=fill{b.extend(format!("{} rg ",draw::rgb(c)).bytes());}if let Some(c)=line{b.extend(format!("{} RG ",draw::rgb(c).to_uppercase()).bytes());}b.extend(&old);b.extend(b" Q");patch(d,num,vec![(t.place.clone(),b)],&[])}
/// Another picture in the place of this one. It keeps its own proportions inside the old frame.
pub fn exchange(d:&mut Doc,num:u32,t:&Thing,file:&[u8])->Out{let (id,w,h)=draw::image(d,file)?;let (a,b)=(t.m[0].hypot(t.m[1]),t.m[2].hypot(t.m[3]));let k=(a/w).min(b/h);let (x,y)=(w*k/a,h*k/b);let s=format!("q {} cm /RI{id} Do Q",draw::matrix(&[x,0.0,0.0,y,(1.0-x)/2.0,(1.0-y)/2.0]));patch(d,num,vec![(t.place.clone(),s.into_bytes())],&[("XObject",format!("RI{id}"),Obj::Ref(id))])}
fn image_object(d:&Doc,num:u32,t:&Thing)->Option<Obj>{let What::Image{name,inline:false}=&t.what else{return None};let mut res=d.page_entry(num,"Resources");for n in &t.place.path{let r=d.at(&d.at(&d.at(&res,"XObject"),n),"Resources");if !r.is_null(){res=r;}}let o=d.at(&d.at(&res,"XObject"),name);matches!(o,Obj::Stream(_)).then_some(o)}
/// The points of a picture, whatever its packing: Windows draws it on a page of its own size.
pub fn picture(d:&Doc,num:u32,t:&Thing)->Option<crate::pdf_view::Picture>{let o=image_object(d,num,t)?;let (w,h)=(d.at(&o,"Width").num()?,d.at(&o,"Height").num()?);if w<1.0||h<1.0||w*h>60e6{return None;}let mut e=Doc::blank(w,h);let mut map=HashMap::new();let Obj::Stream(s)=e.import(d,&o,&mut map) else{return None};let mut s=(*s).clone();s.dict.set("SMask",Obj::Null);s.dict.set("Mask",Obj::Null);let id=e.add(Obj::Stream(Arc::new(s)));let mut p=Pen::default();p.picture(id,&[w,0.0,0.0,h,0.0,0.0]);let n=e.pages[0];p.onto(&mut e,n,false).ok()?;crate::pdf_view::picture(&e.single(n,&[]),0,w as u32,h as u32)}

// ---- blacking out
/// Take everything under these areas out of the page for good.
pub fn redact(d:&mut Doc,num:u32,areas:&[[f64;4]],cover:Option<[f64;3]>)->Out<usize>{
    let p=page::read(d,num);let mut gone=BTreeSet::new();for i in 0..p.glyphs.len(){let r=page::bounds(&p.quad(i));let w=(r[2]-r[0]).max(0.01);let h=(r[3]-r[1]).max(0.01);if areas.iter().any(|a|{let c=page::cross(*a,r);c[2]-c[0]>0.2*w.min(a[2]-a[0])&&c[3]-c[1]>0.25*h.min(a[3]-a[1])}){gone.insert(i);}}
    let n=gone.len();let mut cuts=strip(&p,&gone);let mut needs=vec![];let inside=|r:[f64;4]|areas.iter().any(|a|r[0]>=a[0]-1.0&&r[1]>=a[1]-1.0&&r[2]<=a[2]+1.0&&r[3]<=a[3]+1.0);
    for t in &p.things{let r=t.rect;if !areas.iter().any(|a|page::touches(*a,r)){continue;}match &t.what{What::Path{simple,..}=>{let big=areas.iter().any(|a|(r[2]-r[0])*(r[3]-r[1])>30.0*(a[2]-a[0])*(a[3]-a[1]));if inside(r)||!simple&&!big{cuts.push((t.place.clone(),b"n".to_vec()));}}What::Shade=>{if inside(r){cuts.push((t.place.clone(),vec![]));}}What::Image{inline:true,..}=>cuts.push((t.place.clone(),vec![])),
        What::Image{..}=>{if inside(r){cuts.push((t.place.clone(),vec![]));continue;}let Some(mut q)=picture(d,num,t) else{cuts.push((t.place.clone(),vec![]));continue;};let Some(back)=page::invert(&t.m) else{continue};let c=cover.unwrap_or([1.0;3]);for a in areas{let k=page::corners(&back,*a);let u=page::bounds(&k);let (x0,x1)=((u[0]*q.w as f64).floor().max(0.0) as i32,(u[2]*q.w as f64).ceil().min(q.w as f64) as i32);let (y0,y1)=(((1.0-u[3])*q.h as f64).floor().max(0.0) as i32,((1.0-u[1])*q.h as f64).ceil().min(q.h as f64) as i32);for y in y0..y1{for x in x0..x1{let i=((y*q.w+x)*4) as usize;for (j,v) in [c[2],c[1],c[0]].iter().enumerate(){q.bgra[i+j]=(v*255.0) as u8;}}}}for v in q.bgra.chunks_exact_mut(4){v[3]=255;}
            let id=draw::raster(d,q.w,q.h,&q.bgra);if let Some(o)=image_object(d,num,t){let m=o.at("SMask").clone();if !m.is_null(){d.edit(id,|x|x.set("SMask",m));}}needs.push(("XObject",format!("RI{id}"),Obj::Ref(id)));cuts.push((t.place.clone(),format!("/RI{id} Do").into_bytes()));}}}
    // A stream can hold the words once more next to the drawing.
    patch(d,num,cuts,&needs)?;let b=d.content(num);let clean=without_words(&b);if clean!=b{d.set_content(num,&clean);}
    let notes=d.get(d.object(num).at("Annots"));if !notes.array().is_empty(){let l:Vec<Obj>=notes.array().iter().filter(|a|!d.rect(&d.at(a,"Rect")).is_some_and(|r|areas.iter().any(|a|page::touches(*a,r)))).cloned().collect();if l.len()!=notes.array().len(){d.edit(num,|x|x.set("Annots",Obj::list(l)));}}
    d.edit(num,|x|{for k in ["Thumb","PieceInfo","Metadata"]{x.set(k,Obj::Null);}});d.set_root("StructTreeRoot",Obj::Null);d.set_root("MarkInfo",Obj::Null);if let Some(c)=cover{let mut pen=Pen::default();pen.put(&format!("{} rg",draw::rgb(c)));for a in areas{pen.put(&format!("{} {} {} {} re f",draw::n(a[0]),draw::n(a[1]),draw::n(a[2]-a[0]),draw::n(a[3]-a[1])));}pen.onto(d,num,false)?;}d.rewrite=true;d.touch(num);Ok(n)
}
fn without_words(b:&[u8])->Vec<u8>{let mut l=Lexer::new(b,0);let mut o=vec![];let mut from=0;let mut last:Option<(usize,Obj)>=None;loop{l.skip();let at=l.i;match l.next(false,0){None=>break,Some(Token::Value(v))=>last=Some((at,v)),Some(Token::Word(w))=>{match &b[w.clone()]{b"BDC"=>{if let Some((s,v))=&last&&["ActualText","Alt","E"].iter().any(|k|!v.at(k).is_null()){let mut d=v.entries().cloned().unwrap_or_default();for k in ["ActualText","Alt","E"]{d.set(k,Obj::Null);}o.extend(&b[from..*s]);crate::pdf::print(&Obj::Dict(Arc::new(d)),&mut o,&|_|0);o.push(b' ');from=w.start;}}b"ID"=>{let mut i=w.end+1;while i+2<b.len()&&!(&b[i..i+2]==b"EI"&&matches!(b[i-1],10|13|32)&&matches!(b[i+2],10|13|32)){i+=1;}l.i=(i+2).min(b.len());}_=>{}}last=None;}}}o.extend(&b[from..]);o}
#[cfg(test)]#[path="pdf_edit_tests.rs"]mod tests;

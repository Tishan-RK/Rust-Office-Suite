//! Painting cells. The window, the printer and PDF pages all go through here, at any scale.
use std::{cell::RefCell,collections::{HashMap,HashSet},ptr::{null,null_mut},sync::Arc};
use windows_sys::Win32::Graphics::{Gdi::*,GdiPlus::*};use windows_sys::Win32::Foundation::{RECT,SIZE};
use std::result::Result::Ok;use crate::calc::Rect;use crate::{book::{Book,Edge,Font,Item,Page,Sheet,Style},book_ops::{self,Mark},calc::*,number,objects::{self,Object,Pixels}};
pub fn cref(c:u32)->u32{(c&255)<<16|c&0xff00|c>>16&255}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().collect()}
pub unsafe fn block(dc:HDC,l:i32,t:i32,r:i32,b:i32,c:u32){unsafe{if r>l&&b>t{SetDCBrushColor(dc,cref(c));FillRect(dc,&RECT{left:l,top:t,right:r,bottom:b},GetStockObject(DC_BRUSH) as HBRUSH);}}}
/// Sizes of rows and columns at one scale; `k` is pixels for each pixel at 96 per inch.
#[derive(Clone,Copy)]pub struct Lens<'a>{pub s:&'a Sheet,pub k:f32}
impl Lens<'_>{
    fn px(&self,v:f32)->i32{if v<=0.0{0}else{((v*self.k).round() as i32).max(1)}}
    pub fn w(&self,c:u32)->i32{self.px(self.s.col_px(c))}
    pub fn h(&self,r:u32)->i32{self.px(self.s.row_px(r))}
    /// Distance from the start of one column to the start of another.
    pub fn cols(&self,a:u32,b:u32)->i64{if a>b{return -self.cols(b,a);}let d=self.px(crate::book::width_px(self.s.wide)) as i64;let mut x=(b-a) as i64*d;for q in &self.s.cols{let (l,r)=(q.a.max(a),(q.b+1).min(b));if l<r{x+=(r-l) as i64*(self.w(l) as i64-d);}}x}
    pub fn rows(&self,a:u32,b:u32)->i64{if a>b{return -self.rows(b,a);}let d=self.px((self.s.high*4.0/3.0).round()) as i64;let mut y=(b-a) as i64*d;for (_,r) in self.s.rows.range(a..b){if r.hidden>0{y-=d;}else if let Some(h)=r.height{y+=self.px((h*4.0/3.0).round()) as i64-d;}}y}
    /// The column `x` pixels right of the start of `from`.
    pub fn col_at(&self,from:u32,x:i64)->u32{let mut x=x;let mut c=from;while c+1<COLS{let w=self.w(c) as i64;if x<w{break;}x-=w;c+=1;}c}
    pub fn row_at(&self,from:u32,y:i64)->u32{let mut y=y;let mut r=from;while r+1<ROWS{let h=self.h(r) as i64;if y<h{break;}y-=h;r+=1;}r}
    /// Rows from one on until the space is used up, leaving out hidden ones.
    pub fn row_slots(&self,from:u32,to:u32,at:i32,end:i32)->Vec<Slot>{let mut v=vec![];let mut y=at;let mut r=from;while r<=to&&r<ROWS&&y<end{let h=self.h(r);if h>0{v.push(Slot{i:r,at:y,size:h});}y+=h;r+=1;}v}
    pub fn col_slots(&self,from:u32,to:u32,at:i32,end:i32)->Vec<Slot>{let mut v=vec![];let mut x=at;let mut c=from;while c<=to&&c<COLS&&x<end{let w=self.w(c);if w>0{v.push(Slot{i:c,at:x,size:w});}x+=w;c+=1;}v}
}
/// Where a row or column is painted.
#[derive(Clone,Copy,Debug,PartialEq)]pub struct Slot{pub i:u32,pub at:i32,pub size:i32}
pub struct Ways<'a>{pub k:f32,/// Colour of the grid lines.
    pub grid:Option<u32>,/// For paper: letters that do not fit are left out instead of being cut.
    pub fine:bool,/// The cell that is being written in.
    pub skip:Option<At>,pub marks:&'a HashMap<At,Mark>,/// Show formulas instead of results.
    pub formulas:bool}

// ---- fonts
type Key=(Arc<str>,i32,bool,bool,bool,bool,i32);
#[derive(Default)]struct Faces{list:HashMap<Key,(HFONT,i32,i32)>}
impl Drop for Faces{fn drop(&mut self){for f in self.list.values(){unsafe{DeleteObject(f.0);}}}}
thread_local!{static FACES:RefCell<Faces>=RefCell::default();}
/// A font with its height and the width of a digit, in the units of the device context.
unsafe fn face(dc:HDC,f:&Font,k:f32,angle:i32)->(HFONT,i32,i32){unsafe{
    let size=f.size as f32/20.0*4.0/3.0*k*if f.script!=0{0.66}else{1.0};let key=(f.name.clone(),size.round().max(1.0) as i32,f.bold,f.italic,f.under>0,f.strike,angle);
    if let Some(v)=FACES.with(|c|c.borrow().list.get(&key).copied()){return v;}let mut name=wide(&f.name);name.push(0);let h=CreateFontW(-key.1,0,angle*10,angle*10,if f.bold{700}else{400},f.italic as u32,(f.under>0) as u32,f.strike as u32,1,0,0,5,0,name.as_ptr());
    let old=SelectObject(dc,h);let mut t:TEXTMETRICW=std::mem::zeroed();GetTextMetricsW(dc,&mut t);let mut z:SIZE=std::mem::zeroed();GetTextExtentPoint32W(dc,wide("0").as_ptr(),1,&mut z);SelectObject(dc,old);let v=(h,t.tmHeight,z.cx.max(1));FACES.with(|c|{let c=&mut c.borrow_mut().list;if c.len()>300{for f in c.values(){DeleteObject(f.0);}c.clear();}c.insert(key,v);});v
}}
unsafe fn extent(dc:HDC,t:&[u16])->i32{unsafe{let mut z:SIZE=std::mem::zeroed();GetTextExtentPoint32W(dc,t.as_ptr(),t.len() as i32,&mut z);z.cx}}
/// Room at both sides of a text.
fn pad(k:f32)->i32{(3.0*k).round() as i32}

// ---- what a cell looks like
/// Its style, with what its table and the conditions add.
pub fn style_of(b:&Book,s:&Sheet,a:At,m:Option<&Mark>)->Arc<Style>{
    let own=b.style(s.style_at(a));let t=s.table_at(a).map(|t|book_ops::table_look(b,t,a)).or_else(||s.pivots.iter().find(|p|p.whole().has(a)).map(|p|crate::pivot::look(p,a))).filter(|t|*t!=Default::default());let m=m.map(|m|&m.touch).filter(|t|**t!=Default::default());if t.is_none()&&m.is_none(){return own.clone();}
    let mut q=(**own).clone();if let Some(t)=t{q=book_ops::touched(q,&t,false);}if let Some(m)=m{q=book_ops::touched(q,m,true);}Arc::new(q)
}
fn ground(b:&Book,s:&Style)->Option<u32>{match s.fill.kind{0=>None,1=>Some(b.color(s.fill.ink,0xffffff)),100=>Some(b.color(s.fill.ink,0xffffff)),n=>Some(book_ops::mix(b.color(s.fill.back,0xffffff),b.color(s.fill.ink,0),match n{2=>0.75,3=>0.5,4=>0.25,5=>0.125,6=>0.0625,7..=12=>0.5,_=>0.25}))}}
/// How a value lies when nothing else is said: 1 left, 2 centre, 3 right.
fn side(s:&Style,v:&Value,formulas:bool)->u8{match s.h{0=>if formulas{1}else{match v{Value::Num(_)=>3,Value::Bool(_)|Value::Err(_)=>2,_=>1}},h=>h}}
struct Words{at:At,/// The cell or the joined cells.
    q:RECT,/// Where letters may go.
    clip:RECT,style:Arc<Style>,text:Vec<u16>,color:u32,h:u8,/// Splits a text whose middle is filled up.
    gap:Option<(usize,char)>,rich:Option<Arc<crate::book::Rich>>,number:bool}

#[allow(clippy::too_many_arguments)]pub unsafe fn cells(dc:HDC,b:&Book,s:&Sheet,rows:&[Slot],cols:&[Slot],o:&Ways){unsafe{
    if rows.is_empty()||cols.is_empty(){return;}let lens=Lens{s,k:o.k};let (nr,nc)=(rows.len(),cols.len());let view=Rect{r0:rows[0].i,r1:rows[nr-1].i,c0:cols[0].i,c1:cols[nc-1].i};let u=|v:f32|((v*o.k).round() as i32).max(1);
    let right=cols[nc-1].at+cols[nc-1].size;let merges:Vec<Rect>=s.merges.iter().filter(|m|m.meet(&view).is_some()).copied().collect();let covered=|a:At|merges.iter().find(|m|m.has(a));
    let place=|m:&Rect|{let x=cols[0].at as i64+lens.cols(cols[0].i,m.c0);let y=rows[0].at as i64+lens.rows(rows[0].i,m.r0);RECT{left:x as i32,top:y as i32,right:(x+lens.cols(m.c0,m.c1+1)) as i32,bottom:(y+lens.rows(m.r0,m.r1+1)) as i32}};
    let mut own:Vec<Arc<Style>>=Vec::with_capacity(nr*nc);let mut tone:Vec<Option<u32>>=Vec::with_capacity(nr*nc);
    for r in rows{for c in cols{let a=(r.i,c.i);let st=style_of(b,s,a,o.marks.get(&a));let base=match covered(a){Some(m)if m.start()!=a=>style_of(b,s,m.start(),o.marks.get(&m.start())),_=>st.clone()};tone.push(ground(b,&base));own.push(st);}}
    // Grounds, joined over neighbours of the same colour.
    for (i,r) in rows.iter().enumerate(){let mut j=0;while j<nc{let Some(c)=tone[i*nc+j] else{j+=1;continue};let from=j;while j<nc&&tone[i*nc+j]==Some(c)&&(own[i*nc+j].fill.kind!=100||j==from){j+=1;}let (l,e)=(cols[from].at,cols[j-1].at+cols[j-1].size);let f=own[i*nc+from].fill;if f.kind==100{let to=b.color(f.back,0xffffff);for n in 0..24{block(dc,l,r.at+r.size*n/24,e,r.at+r.size*(n+1)/24,book_ops::mix(c,to,n as f64/23.0));}}else{block(dc,l,r.at,e,r.at+r.size,c);}}}
    // Texts, with the space they take from empty neighbours.
    let mut words:Vec<Words>=vec![];let mut open:HashSet<(usize,u32)>=HashSet::new();let used=s.used();
    for (i,r) in rows.iter().enumerate(){let Some(row)=s.rows.get(&r.i) else{continue};
        let first=row.cells.partition_point(|c|c.0<view.c0);let last=row.cells.partition_point(|c|c.0<=view.c1);let filled=|c:&&(u32,crate::book::Cell)|!c.1.v.is_empty()||o.formulas&&c.1.f.is_some();let before=row.cells[..first].iter().rev().find(filled);let after=row.cells[last..].iter().find(filled);
        for (c,cell) in before.into_iter().chain(&row.cells[first..last]).chain(after){let a=(r.i,*c);if cell.v.is_empty()&&!(o.formulas&&cell.f.is_some())||o.skip==Some(a)||covered(a).is_some(){continue;}let inside=*c>=view.c0&&*c<=view.c1;if !inside&&lens.w(*c)==0{continue;}
            if let Some(w)=line(dc,b,s,a,cell,o,place(&Rect::one(a)),false){let mut w=w;let st=w.style.clone();
                if matches!(w.h,1..=3)&&!st.wrap&&!w.number&&st.turn==0&&!st.shrink{let f=face(dc,&st.font,o.k,0);let old=SelectObject(dc,f.0);let need=extent(dc,&w.text)+2*pad(o.k)+st.indent as i32*u(9.0);SelectObject(dc,old);let have=w.q.right-w.q.left;let empty=|c:u32|s.cell((r.i,c)).is_none_or(|x|x.v.is_empty()&&!(o.formulas&&x.f.is_some()))&&covered((r.i,c)).is_none()&&o.skip!=Some((r.i,c));
                    let (mut l,mut e)=match w.h{1=>(0,need-have),3=>(need-have,0),_=>((need-have+1)/2,(need-have+1)/2)};let mut n=*c+1;while e>0&&n<COLS&&empty(n)&&n<=view.c1+1{let q=lens.w(n);w.clip.right+=q;e-=q;open.insert((i,n-1));n+=1;}let mut n=*c;while l>0&&n>0&&empty(n-1){n-=1;let q=lens.w(n);w.clip.left-=q;l-=q;open.insert((i,n));if n+1<view.c0{break;}}}
                else if w.h==6{let mut n=*c+1;while n<=view.c1+20&&n<COLS&&b.style(s.style_at((r.i,n))).h==6&&s.value((r.i,n)).is_empty(){let q=lens.w(n);w.q.right+=q;open.insert((i,n-1));n+=1;}w.clip=w.q;w.h=2;}
                if !inside&&(w.clip.right<=cols[0].at||w.clip.left>=right){continue;}words.push(w);}}}
    let _=used;for m in &merges{let a=m.start();if let Some(c)=s.cell(a)&&o.skip!=Some(a)&&(!c.v.is_empty()||o.formulas&&c.f.is_some()){let q=place(m);if q.right>q.left&&q.bottom>q.top&&let Some(w)=line(dc,b,s,a,c,o,q,true){words.push(w);}}}
    // Grid lines stay away from colours, joined cells and texts that run on.
    if let Some(k)=o.grid{let t=u(1.0).max(1);let t=if o.fine{(0.6*o.k).round().max(1.0) as i32}else{t.min(1).max(1)};
        for (i,r) in rows.iter().enumerate(){for (j,c) in cols.iter().enumerate(){let a=(r.i,c.i);let me=tone[i*nc+j].is_some();let m=covered(a);let (x,y)=(c.at+c.size,r.at+r.size);
            if !(me||j+1<nc&&tone[i*nc+j+1].is_some()||m.is_some_and(|m|m.c1>c.i)||open.contains(&(i,c.i))){block(dc,x-t,r.at,x,y,k);}
            if !(me||i+1<nr&&tone[(i+1)*nc+j].is_some()||m.is_some_and(|m|m.r1>r.i)){block(dc,c.at,y-t,x,y,k);}}}}
    // Bars and symbols of conditional formats.
    for (i,r) in rows.iter().enumerate(){for c in cols{let _=i;if let Some(m)=o.marks.get(&(r.i,c.i)){if let Some((f,t,k,fade))=m.bar{let w=(c.size-u(3.0)) as f32;let (l,e)=(c.at+u(1.0)+(w*f) as i32,c.at+u(1.0)+(w*t) as i32);let (y,z)=(r.at+u(1.0),r.at+r.size-u(2.0));if fade{let n=(e-l).clamp(0,48);for q in 0..n{block(dc,l+(e-l)*q/n,y,l+(e-l)*(q+1)/n,z,book_ops::mix(k,0xffffff,q as f64/n as f64*0.85));}}else{block(dc,l,y,e,z,k);}}
        if let Some((set,n))=&m.icon{let d=(r.size-u(4.0)).min(u(14.0));symbol(dc,set,*n,c.at+u(3.0),r.at+(r.size-d)/2,d);}}}}
    for w in &words{if o.marks.get(&w.at).is_some_and(|m|m.bare){continue;}write(dc,b,w,o);}
    // Borders lie on the line between two cells.
    for (i,r) in rows.iter().enumerate(){for (j,c) in cols.iter().enumerate(){let a=(r.i,c.i);let e=&own[i*nc+j].border;let m=covered(a);let (x0,y0,x1,y1)=(c.at,r.at,c.at+c.size,r.at+r.size);let q=|v:&Edge,l:i32,t:i32,r:i32,z:i32|{if v.kind>0{rule(dc,v.kind,b.color(v.ink,0),l,t,r,z,o.k);}};
        if m.is_none_or(|m|m.c0==c.i){q(&e.l,x0,y0,x0,y1);}if m.is_none_or(|m|m.c1==c.i){q(&e.r,x1,y0,x1,y1);}if m.is_none_or(|m|m.r0==r.i){q(&e.t,x0,y0,x1,y0);}if m.is_none_or(|m|m.r1==r.i){q(&e.b,x0,y1,x1,y1);}
        if (e.up||e.down)&&e.d.kind>0&&m.is_none_or(|m|m.start()==a){let z=m.map_or(RECT{left:x0,top:y0,right:x1,bottom:y1},&place);let pen=CreatePen(0,u(if e.d.kind>=8{2.0}else{1.0}),cref(b.color(e.d.ink,0)));let old=SelectObject(dc,pen);if e.down{MoveToEx(dc,z.left,z.top,null_mut());LineTo(dc,z.right,z.bottom);}if e.up{MoveToEx(dc,z.left,z.bottom,null_mut());LineTo(dc,z.right,z.top);}SelectObject(dc,old);DeleteObject(pen);}}}
}}
/// A border from one corner to another; it is either upright or level.
#[allow(clippy::too_many_arguments)]unsafe fn rule(dc:HDC,kind:u8,c:u32,l:i32,t:i32,r:i32,b:i32,k:f32){unsafe{
    let one=(k.round() as i32).max(1);let thick=match kind{8..=12=>2*one,7|13=>3*one,_=>one};let up=l==r;let before=if thick==one{one}else{(thick+one)/2};let (from,to)=if up{(t-one,b)}else{(l-one,r)};
    let bar=|a:i32,z:i32,o:i32,w:i32|if up{block(dc,l-before+o,a,l-before+o+w,z,c)}else{block(dc,a,t-before+o,z,t-before+o+w,c)};let dash:&[i32]=match kind{1=>&[1,1],2=>&[2,2],3=>&[4,2],5=>&[8,3,3,3],6=>&[8,3,3,3,3,3],9=>&[9,3],10|12=>&[9,3,3,3],11=>&[9,3,3,3,3,3],_=>&[]};
    if kind==7{bar(from,to,0,one);bar(from,to,2*one,one);}else if dash.is_empty(){bar(from,to,0,thick);}else{let mut a=from+one;let mut i=0;while a<to{let e=(a+dash[i%dash.len()]*one).min(to);if i%2==0{bar(a,e,0,thick);}a=e;i+=1;}}
}}
/// Prepare the text of a cell.
#[allow(clippy::too_many_arguments)]unsafe fn line(dc:HDC,b:&Book,s:&Sheet,a:At,cell:&crate::book::Cell,o:&Ways,q:RECT,_joined:bool)->Option<Words>{unsafe{
    let style=style_of(b,s,a,o.marks.get(&a));let color=b.color(style.font.ink,0);let h=side(&style,&cell.v,o.formulas&&cell.f.is_some());let w=Words{at:a,q,clip:q,style:style.clone(),text:vec![],color,h,gap:None,rich:None,number:false};
    if o.formulas&&cell.f.is_some(){return Some(Words{text:wide(&b.input_text(s.id,a)),..w});}let room=q.right-q.left-(3.0*o.k) as i32;
    if let Value::Num(v)=cell.v{let f=face(dc,&style.font,o.k,0);if v==0.0&&!s.zeros{return None;}let code=number::code(&style.num);let sh=code.number(v,if style.turn==0&&!style.shrink{(room/f.2).max(1) as usize}else{11});let old=SelectObject(dc,f.0);let mut text=wide(&sh.text);let n=extent(dc,&text);SelectObject(dc,old);let mut gap=sh.fill;if n>room+(2.0*o.k) as i32&&!style.shrink&&style.turn==0&&!style.wrap{let c=face(dc,&style.font,o.k,0);let old=SelectObject(dc,c.0);let d=extent(dc,&wide("#")).max(1);SelectObject(dc,old);text=vec![35;(room/d).clamp(1,255) as usize];gap=None;}return Some(Words{text,color:sh.color.unwrap_or(color),gap,number:true,..w});}
    let sh=b.shown(s,a,255);let mut t=sh.text;if !style.wrap&&!t.is_empty(){t=t.replace("\r\n","").replace(['\n','\r'],"");}let rich=cell.rich.clone().filter(|r|r.runs.len()>1||r.runs.iter().any(|r|r.1.is_some()));Some(Words{text:wide(&t),color:sh.color.unwrap_or(color),gap:sh.fill,rich,..w})
}}
unsafe fn write(dc:HDC,b:&Book,w:&Words,o:&Ways){unsafe{
    let st=&w.style;let k=o.k;let p=pad(k);let ind=st.indent as i32*(9.0*k).round() as i32;let (mut l,mut r)=(w.q.left+p,w.q.right-p);match w.h{1=>l+=ind,3=>r-=ind,_=>{}}let mut f=st.font.clone();if st.shrink{let c=face(dc,&f,k,0);let old=SelectObject(dc,c.0);let n=extent(dc,&w.text);SelectObject(dc,old);if n>r-l&&n>0{f.size=((f.size as f32*(r-l).max(1) as f32/n as f32) as u16).max(40);}}
    SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,cref(w.color));SetTextAlign(dc,TA_LEFT|TA_TOP);let one=(k.round() as i32).max(1);let high=|h:i32|match st.v{0=>w.q.top+one,1|3|4=>w.q.top+(w.q.bottom-w.q.top-h)/2,_=>w.q.bottom-one-h}.max(if st.v==0||h>w.q.bottom-w.q.top&&st.wrap{w.q.top+one}else{i32::MIN});
    let keep=SaveDC(dc);IntersectClipRect(dc,w.clip.left,w.clip.top,w.clip.right,w.clip.bottom);
    if st.turn==255{// Letters below each other.
        let c=face(dc,&f,k,0);SelectObject(dc,c.0);let chars:Vec<char>=String::from_utf16_lossy(&w.text).chars().collect();let mut y=high(c.1*chars.len() as i32);for q in chars{let t=wide(&q.to_string());let n=extent(dc,&t);TextOutW(dc,(l+r-n)/2,y,t.as_ptr(),t.len() as i32);y+=c.1;}}
    else if st.turn>0{let deg=if st.turn>90{-(st.turn as i32-90)}else{st.turn as i32};let flat=face(dc,&f,k,0);SelectObject(dc,flat.0);let n=extent(dc,&w.text);let c=face(dc,&f,k,deg);SelectObject(dc,c.0);let (sin,cos)=(deg as f32).to_radians().sin_cos();let (nw,nh)=(n as f32,flat.1 as f32);
        let pts=[(0.0,0.0),(nw*cos,-nw*sin),(nh*sin,nh*cos),(nw*cos+nh*sin,nh*cos-nw*sin)];let (x0,x1)=pts.iter().fold((f32::MAX,f32::MIN),|m,p|(m.0.min(p.0),m.1.max(p.0)));let (y0,y1)=pts.iter().fold((f32::MAX,f32::MIN),|m,p|(m.0.min(p.1),m.1.max(p.1)));
        let (bw,bh)=((x1-x0) as i32,(y1-y0) as i32);let x=match w.h{1=>l,3=>r-bw,_=>(l+r-bw)/2};let y=match st.v{0=>w.q.top+one,1|3|4=>(w.q.top+w.q.bottom-bh)/2,_=>w.q.bottom-one-bh};TextOutW(dc,x-x0 as i32,y-y0 as i32,w.text.as_ptr(),w.text.len() as i32);}
    else if let Some(q)=&w.rich{let runs:Vec<(String,Font)>=q.runs.iter().map(|r|(r.0.clone(),r.1.clone().unwrap_or_else(||f.clone()))).collect();let lines=flow(dc,&runs,k,st.wrap.then_some(r-l));let total:i32=lines.iter().map(|l|l.1).sum();let mut y=high(total);for (bits,h,n) in &lines{let mut x=match w.h{2|6=>(l+r-n)/2,3=>r-n,_=>l};for (t,i,bw) in bits{let e=&runs[*i].1;let c=face(dc,e,k,0);SelectObject(dc,c.0);SetTextColor(dc,cref(if e.ink==f.ink{w.color}else{b.color(e.ink,0)}));let v=wide(t);let y=y+(h-c.1)*4/5-if e.script>0{h/4}else if e.script<0{-h/8}else{0};TextOutW(dc,x,y,v.as_ptr(),v.len() as i32);x+=bw;}y+=h;}}
    else if st.wrap||matches!(w.h,5|7){let c=face(dc,&f,k,0);SelectObject(dc,c.0);let mut q=RECT{left:l,top:0,right:r.max(l+1),bottom:0};let way=DT_WORDBREAK|DT_NOPREFIX|DT_EDITCONTROL;DrawTextW(dc,w.text.as_ptr(),w.text.len() as i32,&mut q,way|DT_CALCRECT);let y=high(q.bottom);let mut q=RECT{left:l,top:y,right:r.max(l+1),bottom:w.clip.bottom.max(y+1)};DrawTextW(dc,w.text.as_ptr(),w.text.len() as i32,&mut q,way|DT_NOCLIP|match w.h{2=>DT_CENTER,3=>DT_RIGHT,_=>DT_LEFT});}
    else{let c=face(dc,&f,k,0);SelectObject(dc,c.0);let mut t=w.text.clone();let mut n=extent(dc,&t);let y=high(c.1)-if f.script>0{c.1/4}else{0};
        if w.h==4&&n>0{let one=t.clone();while n+extent(dc,&one)<=r-l&&t.len()<2000{t.extend(&one);n=extent(dc,&t);}}
        if let Some((at,ch))=w.gap{let s=String::from_utf16_lossy(&t);let head:String=s.chars().take(at).collect();let tail:String=s.chars().skip(at).collect();let (a,z)=(wide(&head),wide(&tail));let (na,nz)=(extent(dc,&a),extent(dc,&z));let d=extent(dc,&wide(&ch.to_string())).max(1);let mut a=a;if ch!=' '{for _ in 0..((r-l-na-nz)/d).clamp(0,500){a.extend(wide(&ch.to_string()));}}TextOutW(dc,l,y,a.as_ptr(),a.len() as i32);TextOutW(dc,(r-nz).max(l+na),y,z.as_ptr(),z.len() as i32);}
        else{let mut x=match w.h{2=>(l+r-n)/2,3=>r-n,_=>l};if o.fine&&(x<w.clip.left||x+n>w.clip.right){// Paper has no way to cut a letter in two.
                while !t.is_empty()&&x+n>w.clip.right{t.pop();n=extent(dc,&t);}while !t.is_empty()&&x<w.clip.left-one{let m=extent(dc,&t[..1]);t.remove(0);x+=m;}}
            TextOutW(dc,x,y,t.as_ptr(),t.len() as i32);if f.under==2||f.under==4{let y=y+c.1-one;block(dc,x,y,x+n,y+one,w.color);}}}
    RestoreDC(dc,keep);
}}
type Line=(Vec<(String,usize,i32)>,i32,i32);
/// Break words with several looks into lines.
unsafe fn flow(dc:HDC,runs:&[(String,Font)],k:f32,room:Option<i32>)->Vec<Line>{unsafe{
    let mut out:Vec<Line>=vec![(vec![],0,0)];for (i,(t,f)) in runs.iter().enumerate(){let c=face(dc,f,k,0);let old=SelectObject(dc,c.0);for (n,part) in t.replace("\r\n","\n").split('\n').enumerate(){if n>0&&room.is_some(){out.push((vec![],c.1,0));}
        for word in part.split_inclusive(' '){let w=extent(dc,&wide(word));let l=out.last().unwrap();if room.is_some_and(|r|l.2+extent(dc,&wide(word.trim_end()))>r)&&!l.0.is_empty(){out.push((vec![],0,0));}let l=out.last_mut().unwrap();l.1=l.1.max(c.1);l.2+=w;if let Some(p)=l.0.last_mut()&&p.1==i{p.0+=word;p.2+=w;}else{l.0.push((word.to_owned(),i,w));}}}SelectObject(dc,old);}out
}}
/// Signs of icon sets, `n` counted from the lowest.
unsafe fn symbol(dc:HDC,set:&str,n:u8,x:i32,y:i32,d:i32){unsafe{
    let count=set.chars().next().and_then(|c|c.to_digit(10)).unwrap_or(3) as i32;let n=n as i32;let gray=set.contains("Gray");let c=if gray{0x7f7f7f}else{match (count,n){(_,0)=>0xd94b3d,(c,n) if n==c-1=>0x3f9c57,(3,_)=>0xe9b430,(4,1)=>0xe58a2e,(4,_)=>0xe9b430,(_,1)=>0xe58a2e,(_,2)=>0xe9b430,_=>0x8fbf4d}};
    let poly=|p:&[(f32,f32)],c:u32|{let v:Vec<PointF>=p.iter().map(|p|PointF{X:x as f32+p.0*d as f32,Y:y as f32+p.1*d as f32}).collect();shape(dc,&v,c);};let ring=|r:f32,from:f32,to:f32|->Vec<(f32,f32)>{(0..=36).map(|i|{let a=(from+(to-from)*i as f32/36.0).to_radians();(0.5+r*a.cos(),0.5+r*a.sin())}).collect()};
    if set.contains("Arrows"){let a=if count==1{0.0}else{90.0-180.0*n as f32/(count-1) as f32};let (s,co)=a.to_radians().sin_cos();let t=|p:(f32,f32)|(0.5+p.0*co-p.1*s,0.5+p.0*s+p.1*co);poly(&[(0.5,0.0),(0.05,-0.45),(0.05,-0.17),(-0.5,-0.17),(-0.5,0.17),(0.05,0.17),(0.05,0.45)].map(t),c);}
    else if set.contains("Flags"){poly(&[(0.12,0.0),(0.95,0.28),(0.25,0.56),(0.25,1.0),(0.12,1.0)],c);}
    else if set.contains("Rating")||set.contains("Boxes"){for i in 0..4{let on=i<if set.contains("Boxes"){n}else{n+1};let l=i as f32*0.26;let h=if set.contains("Boxes"){0.5}else{0.25*(i+1) as f32};poly(&[(l,1.0),(l,1.0-h),(l+0.2,1.0-h),(l+0.2,1.0)],if on{0x3f78c4}else{0xc9ced6});}}
    else if set.contains("Quarters"){poly(&ring(0.5,0.0,360.0),0x595959);poly(&ring(0.42,0.0,360.0),0xffffff);if n<4{let mut p=vec![(0.5,0.5)];p.extend(ring(0.42,-90.0,-90.0+360.0*(4-n) as f32/4.0));poly(&p,0x595959);}}
    else if set.contains("Stars"){let star=|c:u32,half:bool|{let p:Vec<(f32,f32)>=(0..10).map(|i|{let r=if i%2==0{0.5}else{0.2};let a=(i as f32*36.0-90.0).to_radians();((0.5+r*a.cos()).min(if half{0.5}else{1.0}),0.5+r*a.sin())}).collect();poly(&p,c);};star(0xd0d0d0,false);if n>0{star(0xe9b430,n==1);}}
    else if set.contains("Triangles"){match n{0=>poly(&[(0.0,0.25),(1.0,0.25),(0.5,0.85)],c),1=>poly(&[(0.0,0.4),(1.0,0.4),(1.0,0.62),(0.0,0.62)],c),_=>poly(&[(0.0,0.75),(1.0,0.75),(0.5,0.15)],c)}}
    else{let plain=set.contains("Symbols2");if !plain{poly(&ring(0.5,0.0,360.0),c);}if set.contains("Symbols")||set.contains("Signs"){let k=if plain{c}else{0xffffff};match n{0=>{poly(&[(0.27,0.35),(0.35,0.27),(0.73,0.65),(0.65,0.73)],k);poly(&[(0.65,0.27),(0.73,0.35),(0.35,0.73),(0.27,0.65)],k);}1=>{poly(&[(0.44,0.2),(0.56,0.2),(0.56,0.6),(0.44,0.6)],k);poly(&[(0.44,0.68),(0.56,0.68),(0.56,0.8),(0.44,0.8)],k);}_=>poly(&[(0.22,0.52),(0.31,0.43),(0.44,0.56),(0.7,0.28),(0.79,0.37),(0.44,0.74)],k)}}}
}}
unsafe fn shape(dc:HDC,p:&[PointF],c:u32){unsafe{
    if objects::ready()&&GetObjectType(dc)!=OBJ_ENHMETADC as u32{let mut g=null_mut();if GdipCreateFromHDC(dc,&mut g)==0{GdipSetSmoothingMode(g,SmoothingModeAntiAlias8x8);let b=objects::solid(0xff000000|c);GdipFillPolygon(g,b.0,p.as_ptr(),p.len() as i32,FillModeWinding);GdipDeleteGraphics(g);return;}}
    let v:Vec<windows_sys::Win32::Foundation::POINT>=p.iter().map(|p|windows_sys::Win32::Foundation::POINT{x:p.X.round() as i32,y:p.Y.round() as i32}).collect();SetDCBrushColor(dc,cref(c));let (a,b)=(SelectObject(dc,GetStockObject(DC_BRUSH)),SelectObject(dc,GetStockObject(NULL_PEN)));Polygon(dc,v.as_ptr(),v.len() as i32);SelectObject(dc,a);SelectObject(dc,b);
}}

// ---- pictures, shapes and charts
type Sprites=HashMap<(usize,u32),(Arc<Object>,Pixels)>;
thread_local!{static SPRITES:RefCell<(Sprites,usize)>=RefCell::default();}
/// Paint an object with its corner at a point; `k` as for cells.
pub unsafe fn stamp(dc:HDC,o:&Arc<Object>,x:f32,y:f32,k:f32,fine:bool){unsafe{
    if !objects::ready(){return;}let k=k/15.0;let q=if fine{220.0/1440.0}else{k};SPRITES.with(|c|{let (c,used)=&mut *c.borrow_mut();if *used>90_000_000{c.clear();*used=0;}
        let e=match c.entry((Arc::as_ptr(o) as usize,q.to_bits())){std::collections::hash_map::Entry::Occupied(e)=>e.into_mut(),std::collections::hash_map::Entry::Vacant(e)=>{let Some(mut p)=objects::pixels(o,q).ok() else{return};p.data=p.premultiplied();*used+=p.data.len();e.insert((o.clone(),p))}};
        let b=objects::bounds(o);let p=&e.1;let mem=CreateCompatibleDC(null_mut());let mut bi:BITMAPINFO=std::mem::zeroed();bi.bmiHeader=BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:p.w,biHeight:-p.h,biPlanes:1,biBitCount:32,..std::mem::zeroed()};let mut bits:*mut std::ffi::c_void=null_mut();let bmp=CreateDIBSection(mem,&bi,DIB_RGB_COLORS,&mut bits,null_mut(),0);if bmp.is_null(){DeleteDC(mem);return;}
        std::slice::from_raw_parts_mut(bits as *mut u8,p.data.len()).copy_from_slice(&p.data);let old=SelectObject(mem,bmp);let (w,h)=if fine{(((b.2-b.0)*k).round().max(1.0) as i32,((b.3-b.1)*k).round().max(1.0) as i32)}else{(p.w,p.h)};
        GdiAlphaBlend(dc,(x+b.0*k).round() as i32,(y+b.1*k).round() as i32,w,h,mem,0,0,p.w,p.h,BLENDFUNCTION{BlendOp:0,BlendFlags:0,SourceConstantAlpha:255,AlphaFormat:1});SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);});
}}
/// Where an item begins, as seen from the corner of a cell, in pixels.
pub fn item_at(l:&Lens,i:&Item,from:At)->(f32,f32){(l.cols(from.1,i.at.1) as f32+(i.dx*4.0/3.0).min(l.s.col_px(i.at.1).max(1.0))*l.k,l.rows(from.0,i.at.0) as f32+(i.dy*4.0/3.0).min(l.s.row_px(i.at.0).max(1.0))*l.k)}

// ---- sizes that fit
unsafe fn measuring<T>(f:impl FnOnce(HDC)->T)->T{unsafe{let dc=CreateCompatibleDC(null_mut());let v=f(dc);DeleteDC(dc);v}}
/// The width a column needs, in pixels at 96 per inch.
pub fn best_width(b:&Book,s:&Sheet,c:u32,only:Option<(u32,u32)>)->Option<f32>{unsafe{measuring(|dc|{let mut best=0;let (a,z)=only.unwrap_or((0,ROWS-1));for (r,row) in s.rows.range(a..=z).take(50_000){let Some(x)=row.get(c) else{continue};if x.v.is_empty()||row.hidden>0||s.merged((*r,c)).is_some_and(|m|m.c1>m.c0){continue;}let st=style_of(b,s,(*r,c),None);let t=b.shown(s,(*r,c),11).text;let f=face(dc,&st.font,1.0,0);let old=SelectObject(dc,f.0);let mut n=t.lines().map(|l|extent(dc,&wide(l))).max().unwrap_or(0);SelectObject(dc,old);
        if st.turn>0{let t=if st.turn==255||st.turn==90||st.turn==180{0.0}else{(if st.turn>90{st.turn-90}else{st.turn} as f32).to_radians().cos()};n=(n as f32*t) as i32+f.1;}let table=s.tables.iter().any(|t|t.filter&&t.head&&t.rect.r0==*r&&t.rect.has((*r,c)))||s.filter.rect.is_some_and(|q|q.r0==*r&&q.has((*r,c)))||s.pivots.iter().any(|p|p.field_at((*r,c)).is_some());best=best.max(n+7+st.indent as i32*9+if table{17}else{0});}(best>0).then_some(best as f32)})}}
/// The height a row needs, in points; None when the usual one will do.
pub fn best_height(b:&Book,s:&Sheet,r:u32)->Option<f32>{unsafe{measuring(|dc|{let row=s.rows.get(&r)?;let mut best=0;for (c,x) in &row.cells{let st=b.style(x.style);if s.merged((r,*c)).is_some(){continue;}let f=face(dc,&st.font,1.0,0);let mut h=f.1+2;
        if !x.v.is_empty()&&(st.wrap||st.turn>0){let t=wide(&b.shown(s,(r,*c),11).text);let old=SelectObject(dc,f.0);if st.turn==255{h=f.1*t.len() as i32+2;}else if st.turn>0{let a=(if st.turn>90{st.turn-90}else{st.turn} as f32).to_radians();h=(extent(dc,&t) as f32*a.sin()+f.1 as f32*a.cos()) as i32+3;}else{let room=s.col_px(*c) as i32-6-st.indent as i32*9;if let Some(q)=&x.rich{let runs:Vec<_>=q.runs.iter().map(|r|(r.0.clone(),r.1.clone().unwrap_or_else(||st.font.clone()))).collect();h=flow(dc,&runs,1.0,Some(room.max(1))).iter().map(|l|l.1).sum::<i32>()+2;}else{let mut q=RECT{left:0,top:0,right:room.max(1),bottom:0};DrawTextW(dc,t.as_ptr(),t.len() as i32,&mut q,DT_WORDBREAK|DT_NOPREFIX|DT_EDITCONTROL|DT_CALCRECT);h=q.bottom+2;}}SelectObject(dc,old);}
        best=best.max(h);}let usual=(s.high*4.0/3.0).round() as i32;(best>usual).then_some((best.min(545) as f32)*0.75)})}}
/// Rows whose height nobody has set follow their contents.
pub fn fit_rows(b:&mut Book,sheet:u32,rows:&[u32]){for r in rows{let Some(s)=b.sheet(sheet) else{return};if s.rows.get(r).is_none_or(|w|w.custom){continue;}let h=best_height(b,s,*r);if s.rows[r].height!=h&&(h.is_some()||s.rows[r].height.is_some_and(|x|x>s.high)){b.sheet_mut(sheet).unwrap().row_mut(*r).height=h;}}}

// ---- paper
pub const PAPERS:[(u32,&str,i32,i32);10]=[(9,"A4",11906,16838),(8,"A3",16838,23811),(11,"A5",8391,11906),(1,"Letter",12240,15840),(5,"Legal",12240,20160),(3,"Tabloid",15840,24480),(7,"Executive",10440,15120),(13,"B5",10319,14572),(12,"B4",14572,20639),(6,"Statement",7920,12240)];
/// Width and height of the paper in twips.
pub fn paper(p:&Page)->(i32,i32){let (w,h)=PAPERS.iter().find(|x|x.0==p.paper).map_or((11906,16838),|x|(x.2,x.3));if p.landscape{(h,w)}else{(w,h)}}
pub struct Plan{pub size:(i32,i32),/// How much the cells are shrunk.
    pub scale:f32,pub pages:Vec<Rect>,pub rows:Option<(u32,u32)>,pub cols:Option<(u32,u32)>}
fn areas_of(b:&Book,s:&Sheet,name:&str)->Vec<Rect>{let mut v=vec![];if let Some(n)=b.names.iter().find(|n|n.sheet==Some(s.id)&&n.name.eq_ignore_ascii_case(name)){visit(&n.node,&mut|n|if let Node::Ref(r)=n{v.push(r.rect());});}v}
pub fn print_area(b:&Book,s:&Sheet)->Vec<Rect>{areas_of(b,s,"_xlnm.Print_Area")}
pub fn plan(b:&Book,s:&Sheet)->Plan{
    let p=&s.page;let size=paper(p);let m=p.margins.map(|v|v as f32*96.0);let room=(((size.0 as f32/15.0)-m[0]-m[1]).max(40.0)-if p.heads{40.0}else{0.0},((size.1 as f32/15.0)-m[2]-m[3]).max(40.0)-if p.heads{20.0}else{0.0});
    let (mut rows,mut cols)=(None,None);for r in areas_of(b,s,"_xlnm.Print_Titles"){if r.all_cols(){rows=Some((r.r0,r.r1));}else if r.all_rows(){cols=Some((r.c0,r.c1));}}
    let mut areas=print_area(b,s);let own=!areas.is_empty();if !own{let u=s.drawn();let mut u=Rect{r0:0,c0:0,..u};let l=Lens{s,k:1.0};for i in &s.items{let (x,y)=item_at(&l,i,(0,0));let b=objects::bounds(&i.object);u=u.join(&Rect{r0:0,c0:0,r1:l.row_at(0,(y+b.3/15.0-1.0).max(0.0) as i64),c1:l.col_at(0,(x+b.2/15.0-1.0).max(0.0) as i64)});}
        let nothing=u.single()&&s.value((0,0)).is_empty()&&s.items.is_empty()&&s.rows.get(&0).is_none_or(|r|r.cells.iter().all(|c|c.1.style==0));if nothing{return Plan{size,scale:1.0,pages:vec![],rows,cols};}areas.push(u);}
    let cut=|from:u32,to:u32,space:f32,breaks:&[u32],title:Option<(u32,u32)>,len:&dyn Fn(u32)->f32|->Vec<(u32,u32)>{let mut v=vec![];let mut a=from;let mut x=0.0;let head:f32=title.map_or(0.0,|t|(t.0..=t.1).map(len).sum());for i in from..=to{let w=len(i);let room=space-if title.is_some_and(|t|a>t.1){head}else{0.0};if i>a&&(x+w>room+0.5||breaks.contains(&i)){v.push((a,i-1));a=i;x=0.0;}x+=w;}v.push((a,to));v};
    let split=|k:f32|->Vec<(Vec<(u32,u32)>,Vec<(u32,u32)>)>{areas.iter().map(|q|(cut(q.r0,q.r1,room.1/k,if p.fit.is_some(){&[]}else{&p.rows},rows,&|r|s.row_px(r)),cut(q.c0,q.c1,room.0/k,if p.fit.is_some(){&[]}else{&p.cols},cols,&|c|s.col_px(c)))).collect()};
    let scale=match p.fit{Some((w,h))=>{let ok=|k:f32|{let v=split(k);(w==0||v.iter().map(|v|v.1.len()).max().unwrap_or(0)<=w as usize)&&(h==0||v.iter().map(|v|v.0.len()).sum::<usize>()<=h as usize)};let (mut lo,mut hi)=(10,100);if ok(1.0){lo=100;}else{while hi-lo>1{let m=(lo+hi)/2;if ok(m as f32/100.0){lo=m;}else{hi=m;}}}lo as f32/100.0},None=>p.scale.clamp(10,400) as f32/100.0};
    let mut pages=vec![];for (r,c) in split(scale){let mut one=|r:&(u32,u32),c:&(u32,u32)|pages.push(Rect{r0:r.0,r1:r.1,c0:c.0,c1:c.1});if p.down_first{for c in &c{for r in &r{one(r,c);}}}else{for r in &r{for c in &c{one(r,c);}}}}
    // Pages in the middle of nowhere are left out.
    if pages.len()>1&&!own{let l=Lens{s,k:1.0};let has=|q:&Rect|s.rows.range(q.r0..=q.r1).any(|(_,r)|r.cells.iter().any(|c|c.0>=q.c0&&c.0<=q.c1&&(!c.1.v.is_empty()||c.1.style>0)))||s.items.iter().any(|i|{let (x,y)=item_at(&l,i,(q.r0,q.c0));let b=objects::bounds(&i.object);x+b.2/15.0>0.0&&y+b.3/15.0>0.0&&(x as i64)<l.cols(q.c0,q.c1+1)&&(y as i64)<l.rows(q.r0,q.r1+1)});let last=pages.iter().rposition(&has).unwrap_or(0);pages.truncate(last+1);}
    Plan{size,scale,pages,rows,cols}
}
pub struct About<'a>{pub page:usize,pub total:usize,pub file:&'a str,pub folder:&'a str}
/// Texts of a header or footer: left, middle and right, each with its looks.
pub fn band(t:&str,s:&Sheet,o:&About)->[Vec<(String,Font)>;3]{
    let base=Font{name:"Calibri".into(),size:200,bold:false,italic:false,under:0,strike:false,script:0,ink:crate::book::Ink::Auto};let mut v:[Vec<(String,Font)>;3]=Default::default();let mut f=base.clone();let mut at=1;let mut c=t.chars().peekable();
    while let Some(x)=c.next(){let mut put=|s:&str,f:&Font|{if let Some(l)=v[at].last_mut()&&l.1==*f{l.0+=s;}else{v[at].push((s.into(),f.clone()));}};if x!='&'{put(&x.to_string(),&f);continue;}
        match c.next(){Some('L')=>{at=0;f=base.clone();}Some('C')=>{at=1;f=base.clone();}Some('R')=>{at=2;f=base.clone();}Some('P')=>put(&o.page.to_string(),&f),Some('N')=>put(&o.total.to_string(),&f),Some('D')=>put(&number::code(number::short_date()).number(number::now().floor(),15).text,&f),Some('T')=>put(&number::code("h:mm AM/PM").number(number::now(),15).text,&f),Some('F')=>put(o.file,&f),Some('Z')=>put(o.folder,&f),Some('A')=>put(&s.name,&f),Some('&')=>put("&",&f),Some('B')=>f.bold=!f.bold,Some('I')=>f.italic=!f.italic,Some('U')=>f.under=(f.under==0) as u8,Some('E')=>f.under=if f.under==0{2}else{0},Some('S')=>f.strike=!f.strike,Some('X')=>f.script=(f.script==0) as i8,Some('Y')=>f.script=-((f.script==0) as i8),
            Some('K')=>{let h:String=(0..6).filter_map(|_|c.next()).collect();if let Ok(k)=u32::from_str_radix(&h,16){f.ink=crate::book::Ink::Rgb(k);}}Some('"')=>{let mut n=String::new();for x in c.by_ref(){if x=='"'{break;}n.push(x);}let (a,b)=n.split_once(',').unwrap_or((&n,""));if a!="-"&&!a.is_empty(){f.name=a.into();}f.bold=b.contains("Bold");f.italic=b.contains("Italic");}
            Some(d) if d.is_ascii_digit()=>{let mut n=d.to_string();while let Some(x)=c.peek().filter(|c|c.is_ascii_digit()){n.push(*x);c.next();}f.size=(n.parse::<u16>().unwrap_or(10).clamp(1,200))*20;}_=>{}}}v
}
/// Paint one page; `u` is the number of units for each twip.
pub unsafe fn page(dc:HDC,b:&Book,s:&Sheet,p:&Plan,n:usize,o:&About,u:f32,fine:bool){unsafe{
    let q=&s.page;let m=q.margins.map(|v|(v*1440.0) as f32*u);let k=15.0*u*p.scale;let l=Lens{s,k};let (w,h)=(p.size.0 as f32*u,p.size.1 as f32*u);
    for (t,top) in [(&q.header,true),(&q.footer,false)]{if t.is_empty(){continue;}for (i,runs) in band(t,s,o).iter().enumerate(){let text:String=runs.iter().map(|r|r.0.as_str()).collect();if text.is_empty(){continue;}let lines=flow(dc,runs,15.0*u,Some(i32::MAX));let total:i32=lines.iter().map(|l|l.1).sum();let mut y=if top{m[4] as i32}else{(h-m[5]) as i32-total};for (bits,lh,n) in &lines{let mut x=match i{0=>m[0] as i32,1=>((w-*n as f32)/2.0) as i32,_=>(w-m[1]) as i32-n};SetBkMode(dc,TRANSPARENT as i32);for (t,j,bw) in bits{let c=face(dc,&runs[*j].1,15.0*u,0);let old=SelectObject(dc,c.0);SetTextColor(dc,cref(b.color(runs[*j].1.ink,0)));let v=wide(t);TextOutW(dc,x,y+lh-c.1,v.as_ptr(),v.len() as i32);SelectObject(dc,old);x+=bw;}y+=lh;}}}
    let Some(r)=p.pages.get(n) else{return};let (hx,hy)=if q.heads{((38.0*k) as i32,(20.0*k) as i32)}else{(0,0)};let (mut x,mut y)=(m[0] as i32,m[2] as i32);let tr=p.rows.filter(|t|r.r0>t.1);let tc=p.cols.filter(|t|r.c0>t.1);let tw=tc.map_or(0,|t|l.cols(t.0,t.1+1) as i32);let th=tr.map_or(0,|t|l.rows(t.0,t.1+1) as i32);let (cw,ch)=(l.cols(r.c0,r.c1+1) as i32,l.rows(r.r0,r.r1+1) as i32);
    if q.middle.0{x=((w-m[1]+m[0]) as i32-hx-tw-cw)/2;}if q.middle.1{y=((h-m[3]+m[2]) as i32-hy-th-ch)/2;}let (x0,y0)=(x+hx,y+hy);
    let mut rs=tr.map_or(vec![],|t|l.row_slots(t.0,t.1,y0,i32::MAX));let mut cs=tc.map_or(vec![],|t|l.col_slots(t.0,t.1,x0,i32::MAX));let (r2,c2)=(l.row_slots(r.r0,r.r1,y0+th,i32::MAX),l.col_slots(r.c0,r.c1,x0+tw,i32::MAX));let grid=q.grid.then_some(0xb0b0b0);
    let none=HashMap::new();let mut known=HashMap::new();for (a,z) in [(&rs,&cs),(&rs,&c2),(&r2,&cs),(&r2,&c2)]{if a.is_empty()||z.is_empty(){continue;}let view=Rect{r0:a[0].i,r1:a[a.len()-1].i,c0:z[0].i,c1:z[z.len()-1].i};let marks=if s.rules.is_empty(){none.clone()}else{b.marks(s.id,view,&mut known)};let keep=SaveDC(dc);let e=(z[z.len()-1].at+z[z.len()-1].size+k as i32,a[a.len()-1].at+a[a.len()-1].size+k as i32);IntersectClipRect(dc,z[0].at-2*k as i32,a[0].at-2*k as i32,e.0,e.1);cells(dc,b,s,a,z,&Ways{k,grid,fine,skip:None,marks:&marks,formulas:false});RestoreDC(dc,keep);}
    let keep=SaveDC(dc);IntersectClipRect(dc,x0+tw,y0+th,x0+tw+cw+k as i32,y0+th+ch+k as i32);for i in &s.items{let at=item_at(&l,i,(r.r0,r.c0));stamp(dc,&i.object,(x0+tw) as f32+at.0,(y0+th) as f32+at.1,k,fine);}RestoreDC(dc,keep);
    rs.extend(r2);cs.extend(c2);if q.heads{let f=face(dc,&Style::default().font,k,0);let old=SelectObject(dc,f.0);SetTextColor(dc,0);SetBkMode(dc,TRANSPARENT as i32);let t=(0.6*k).max(1.0) as i32;let center=|t:&str,a:i32,b:i32,w:i32,h:i32|{let v=wide(t);let n=extent(dc,&v);TextOutW(dc,a+(w-n)/2,b+(h-f.1)/2,v.as_ptr(),v.len() as i32);};let end=(cs.last().map_or(x0,|c|c.at+c.size),rs.last().map_or(y0,|r|r.at+r.size));
        for c in &cs{center(&col_name(c.i),c.at,y,c.size,hy);block(dc,c.at+c.size-t,y,c.at+c.size,y0,0x808080);}for r in &rs{center(&(r.i+1).to_string(),x,r.at,hx,r.size);block(dc,x,r.at+r.size-t,x0,r.at+r.size,0x808080);}block(dc,x,y0-t,end.0,y0,0x808080);block(dc,x0-t,y,x0,end.1,0x808080);block(dc,x,y,end.0,y+t,0x808080);block(dc,x,y,x+t,end.1,0x808080);SelectObject(dc,old);}
}}
/// The words of a page in reading order.
pub fn page_text(b:&Book,s:&Sheet,p:&Plan,n:usize,o:&About)->String{let mut t=String::new();for h in [&s.page.header,&s.page.footer]{for v in band(h,s,o){for r in v{t+=&r.0;}t.push('\n');}}let Some(r)=p.pages.get(n) else{return t};let mut add=|a:(u32,u32),z:(u32,u32)|for (y,w) in s.rows.range(a.0..=a.1){for (c,_) in w.cells.iter().filter(|c|c.0>=z.0&&c.0<=z.1&&!c.1.v.is_empty()){t+=&b.shown(s,(*y,*c),255).text;t.push('\t');}t.push('\n');};let cols=(p.cols.map_or(r.c0,|c|c.0.min(r.c0)),r.c1);if let Some(h)=p.rows.filter(|h|r.r0>h.1){add(h,cols);}add((r.r0,r.r1),cols);t}
/// Pages of several sheets as a PDF.
pub fn pdf(b:&Book,sheets:&[u32],file:&str,folder:&str)->std::io::Result<Vec<u8>>{unsafe{
    let plans:Vec<(Arc<Sheet>,Plan)>=sheets.iter().filter_map(|i|b.sheet(*i)).filter(|s|s.is_cells()).map(|s|(s.clone(),plan(b,s))).collect();let total:usize=plans.iter().map(|p|p.1.pages.len()).sum();if total==0{return Err(std::io::Error::other("There is nothing on this sheet to print."));}
    if total>1000{return Err(std::io::Error::other(format!("This would be {total} pages; a PDF can have up to 1000. Set a print area on the Page layout tab.")));}
    let screen=GetDC(null_mut());let r=(||{let mut pdf=crate::pdf_export::Pdf::new(total,plans[0].1.size.0,plans[0].1.size.1)?;let mut fonts=crate::pdf_text::Fonts::default();let mut marks=vec![];let mut n=0;
        for (s,p) in &plans{if !p.pages.is_empty(){marks.push((1u8,s.name.clone(),n));}for i in 0..p.pages.len(){n+=1;let o=About{page:n,total,file,folder};pdf.paper(p.size.0,p.size.1);let img=record(screen,b,s,p,i,&o)?;let dpi:f64=if total>60{110.0}else{170.0};let (w,h)=((p.size.0 as f64/1440.0*dpi) as i32,(p.size.1 as f64/1440.0*dpi) as i32);let (image,spans)=img.split(screen,w,h,&page_text(b,s,p,i,&o),&mut fonts)?;pdf.text_page(&image,&spans,&fonts.list)?;}}
        if marks.len()>1{pdf.outline(&marks);}pdf.finish_with(&fonts.list)})();ReleaseDC(null_mut(),screen);r
}}
/// A page as a drawing that can be painted at any size.
pub unsafe fn record(screen:HDC,b:&Book,s:&Sheet,p:&Plan,n:usize,o:&About)->std::io::Result<crate::pdf_text::Recording>{unsafe{crate::pdf_text::Recording::new(screen,p.size.0,p.size.1,|dc|{let keep=SaveDC(dc);SetMapMode(dc,MM_ANISOTROPIC);SetWindowExtEx(dc,1440,1440,null_mut());SetViewportExtEx(dc,GetDeviceCaps(screen,LOGPIXELSX as i32),GetDeviceCaps(screen,LOGPIXELSY as i32),null_mut());page(dc,b,s,p,n,o,1.0,true);RestoreDC(dc,keep);let _=null::<u8>();Ok(())})}}
#[cfg(test)]#[path="sheet_view_tests.rs"]mod tests;

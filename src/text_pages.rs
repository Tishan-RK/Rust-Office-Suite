//! Lines on pages: sections with their own paper, columns, tables whose heading rows
//! repeat, and text that flows around objects. All lengths are twips.
use crate::{docx::{Align,CellLook,ListKind,PageSetup,Paragraph},objects::{AROUND,INLINE,Object},text_lines::{Row,Shaped,Shaper,Stops},text_store::*};
use std::{collections::{HashMap,HashSet},ops::Range,rc::Rc};
const CELL_PAD:f32=108.0;/// Space kept beside an object, and the narrowest place that still takes text.
const BESIDE:f32=180.0;const NARROW:f32=1440.0;const MOST_PAGES:usize=5000;
/// A part of the document with its own paper. `end` is the first place behind it.
#[derive(Clone,Debug,Default,PartialEq)]pub struct Section{pub end:usize,pub setup:PageSetup,/// Top and bottom of the text on ordinary, first and even pages, when headers need room.
    pub room:Option<[(f32,f32);3]>,/// Headers and footers as they are shown.
    pub heads:[u16;6],/// Even pages have their own headers.
    pub even:bool}
#[derive(Clone)]pub struct Line{/// First unit of the paragraph; `row` counts from there.
    pub para:usize,pub text:Rc<Shaped>,pub row:Row,pub x:f32,pub top:f32,pub base:f32,pub bottom:f32,/// A heading row shown again.
    pub again:bool,/// Bullet or number in front, and where it stands.
    pub label:Option<Label>,/// Edges of the paragraph.
    pub span:(f32,f32)}
/// `x` counts from the edge of the column; `shift` moves the first line behind a wide number.
#[derive(Clone,Debug)]pub struct Label{pub text:Rc<str>,pub x:f32,pub shift:f32}
#[derive(Clone,Debug)]pub struct Boxed{pub at:[f32;4],pub look:CellLook,pub mark:usize,pub again:bool}
#[derive(Clone,Debug)]pub struct Float{pub at:usize,pub place:[f32;4],pub wrap:u8}
#[derive(Clone)]pub struct Page{pub setup:PageSetup,/// Top and bottom of the text.
    pub area:(f32,f32),/// 1 is the first page of a part that has its own header there, 2 an even page with its own.
    pub kind:u8,/// The number that is printed.
    pub number:i32,pub section:usize,pub lines:Vec<Line>,pub boxes:Vec<Boxed>,pub floats:Vec<Float>}
#[derive(Clone,Default)]pub struct Pages{pub pages:Vec<Page>}
#[derive(Default)]pub struct Cache{shaped:HashMap<u64,(Rc<Shaped>,u32)>,turn:u32,/// Widths of bullets and numbers.
    marks:HashMap<(Rc<str>,String,u16,bool,bool),f32>}
impl Cache{fn get(&mut self,f:&mut Shaper,s:&Store,r:Range<usize>)->Rc<Shaped>{let k=s.print(r.clone());let turn=self.turn;let v=self.shaped.entry(k).or_insert_with(||(Rc::new(f.shape(s,r)),turn));v.1=turn;v.0.clone()}
    fn clean(&mut self){let t=self.turn;self.shaped.retain(|_,v|t.wrapping_sub(v.1)<3);self.turn=t.wrapping_add(1);}}
fn columns(p:PageSetup)->(usize,f32){let n=p.columns.clamp(1,4) as i32;(n as usize,((p.width-p.left-p.right-(n-1)*p.gutter)/n).max(360) as f32)}
/// Left and right edge of a paragraph's text, and the shift of its first line.
fn sides(p:&Paragraph,l:f32,r:f32)->(f32,f32,f32){let (left,first)=p.indent();let a=l+left as f32;(a,(r-p.spacing.right as f32).max(a+240.0),if p.list!=ListKind::None{0.0}else{first as f32})}
/// Free places of a strip beside the objects in it.
fn free(l:f32,r:f32,top:f32,bottom:f32,block:&[Float])->Vec<(f32,f32)>{let mut v=vec![(l,r)];for b in block.iter().filter(|b|b.wrap==AROUND&&b.place[1]<bottom-0.5&&b.place[3]>top+0.5){let (a,z)=(b.place[0]-BESIDE,b.place[2]+BESIDE);v=v.into_iter().flat_map(|(x,y)|if z<=x||a>=y{vec![(x,y)]}else{vec![(x,a.min(y)),(z.max(x),y)]}).filter(|(x,y)|y>x).collect();}
    if v!=[(l,r)]{v.retain(|(x,y)|y-x>=NARROW.min(r-l));}v}
/// Lines of a paragraph from one of its units on, until they are clearly past `limit`.
#[allow(clippy::too_many_arguments)]fn lines(text:&Rc<Shaped>,p:&Paragraph,para:usize,from:usize,l:f32,r:f32,top:f32,limit:f32,block:&[Float],label:Option<Label>)->Vec<Line>{
    let (left,right,mut first)=sides(p,l,r);if let Some(v)=&label{first=v.shift;}let own=p.indent();let stops=Stops{tabs:&p.tabs,hang:if own.1<0{own.0 as f32}else{0.0},edge:right-l};let k=p.spacing.line as f32/240.0;let mut out:Vec<Line>=vec![];let mut y=top;let mut at=from;let n=text.len();let mut beyond=0;
    loop{
        let shift=if at==0{first}else{0.0};let mut high=(text.up+text.down)*k;let mut line:Vec<(f32,f32,Row)>=vec![];
        for _ in 0..64{
            // The height of a line is only known when it is filled, and what is free depends on it.
            line.clear();let places=free((left+shift).min(right-240.0),right,y,y+high,block);let whole=places.len()==1&&!block.iter().any(|b|b.wrap==AROUND&&b.place[1]<y+high&&b.place[3]>y);let mut a=at;
            for (x,z) in &places{if a>=n&&!line.is_empty(){break;}if let Some(row)=text.fill(a,z-x,x-l,whole,&stops){a=row.units.end;let hard=a>0&&row.units.end>row.units.start&&matches!(text.units[a-1],LINE|PAGE);line.push((*x,*z,row));if hard{break;}}else{continue;}}
            let need=line.iter().map(|v|(v.2.up+v.2.down)*k).fold(0.0,f32::max);
            if line.is_empty(){let down=block.iter().filter(|b|b.wrap==AROUND&&b.place[1]<y+high&&b.place[3]>y+0.5).map(|b|b.place[3]).fold(f32::MAX,f32::min);if down==f32::MAX{break;}y=down;continue;}
            if need<=high+0.5||places==[((left+shift).min(right-240.0),right)]&&free((left+shift).min(right-240.0),right,y,y+need,block)==places{high=need;break;}high=need;
        }
        if line.is_empty(){let row=text.fill(at,right-left,left-l,true,&stops).unwrap_or_default();high=(row.up+row.down)*k;line.push((left,right,row));}
        let down=line.iter().map(|v|v.2.down).fold(0.0,f32::max);let base=y+high-down;let last=line.last().map_or(n,|v|v.2.units.end);
        for (x,z,mut row) in line{let room=z-x;let hard=row.units.end>=n||matches!(text.units[row.units.end-1],LINE|PAGE);
            let x=match p.align{Align::Left=>x,Align::Center=>x+(room-row.w).max(0.0)/2.0,Align::Right=>x+(room-row.w).max(0.0),Align::Justify=>{if !hard{text.justify(&mut row,room);}x}};
            out.push(Line{para,text:text.clone(),x,top:y,base,bottom:y+high,again:false,label:if row.units.start==0&&out.is_empty(){label.clone()}else{None},span:(left+own.1.min(0) as f32,right),row});}
        y+=high;let stuck=last<=at&&last<n;at=if stuck{at+1}else{last};
        if at>=n&&!(at>from&&text.units[n-1]==LINE&&out.last().is_some_and(|v|v.row.units.start<n)){break;}
        if y>limit{beyond+=1;if beyond>3{break;}}if out.last().is_some_and(|v|v.row.units.end>v.row.units.start&&text.units[v.row.units.end-1]==PAGE){break;}
    }out
}
fn axis(rel:u8,align:u8,at:i32,size:i32,total:i32,start:i32,end:i32,own:f32)->f32{let (a,z)=if rel==0{(0.0,total as f32)}else{(start as f32,(total-end) as f32)};match align{1=>a,2=>(a+z-size as f32)/2.0,3=>z-size as f32,_=>at as f32+match rel{0=>0.0,1=>start as f32,_=>own}}}
/// Where an object that is not in line stands when its paragraph begins at `x`,`y`.
pub fn stand(o:&Object,p:PageSetup,x:f32,y:f32)->[f32;4]{let q=&o.place;let x=axis(q.hrel,q.halign,q.x,o.w,p.width,p.left,p.right,x);let y=axis(q.vrel,q.valign,q.y,o.h,p.height,p.top,p.bottom,y);[x,y,x+o.w as f32,y+o.h as f32]}
#[derive(Clone)]struct Mark{zone:f32,/// A page whose columns may be evened out later.
    held:Option<Rc<Page>>,pages:usize,lines:usize,boxes:usize,floats:usize,col:usize,y:f32,gap:f32,kin:u32,fresh:bool,at:usize,section:usize}
struct Cell{lines:Vec<Line>,floats:Vec<Float>,look:CellLook,left:f32,right:f32,mark:usize,/// Where the rest of a divided cell begins.
    from:f32,done:usize,high:f32}
struct Flow<'a>{s:&'a Store,f:&'a mut Shaper,c:&'a mut Cache,sections:&'a [Section],out:Pages,col:usize,y:f32,/// Top of the columns; lower than the margin when the part began on this page.
    zone:f32,/// Space wanted below the last paragraph, and what kind it was.
    gap:f32,kin:u32,/// Nothing stands in this column yet.
    fresh:bool,section:usize,/// The next page is the first one of its part.
    opens:bool,/// Bullets and numbers by the end of their paragraph.
    labels:HashMap<usize,Rc<str>>,/// Paragraphs that have to begin a column.
    pushed:HashSet<usize>,/// Objects that push away text which comes before them.
    early:HashMap<usize,(usize,Float)>,tried:HashSet<usize>}
impl Flow<'_>{
    fn setup(&self)->PageSetup{self.sections.get(self.section).map_or_else(PageSetup::default,|s|s.setup)}
    fn page(&mut self)->&mut Page{self.out.pages.last_mut().unwrap()}
    fn bottom(&self)->f32{self.out.pages.last().map_or(0.0,|p|p.area.1)}
    fn left(&self)->f32{let p=self.setup();let (_,w)=columns(p);p.left as f32+self.col as f32*(w+p.gutter as f32)}
    fn width(&self)->f32{columns(self.setup()).1}
    fn new_page(&mut self){let mut setup=self.setup();if let Some(q)=self.sections.get(self.section){setup.heads=q.heads;}let n=self.out.pages.len();let floats=self.early.values().filter(|v|v.0==n).map(|v|v.1.clone()).collect();let opens=std::mem::take(&mut self.opens);
        let number=if opens&&setup.number>=0{setup.number}else{self.out.pages.last().map_or(1,|p|p.number+1)};let q=self.sections.get(self.section);let kind=if opens&&setup.first{1}else if number%2==0&&q.is_some_and(|q|q.even){2}else{0};
        let area=q.and_then(|q|q.room).map_or((setup.top as f32,(setup.height-setup.bottom).max(setup.top+240) as f32),|r|r[kind as usize]);self.out.pages.push(Page{setup,area,kind,number,section:self.section,lines:vec![],boxes:vec![],floats});self.col=0;self.zone=area.0;self.y=self.zone;self.gap=0.0;self.fresh=true;}
    fn next(&mut self){if self.col+1<columns(self.setup()).0{self.col+=1;self.y=self.zone;self.gap=0.0;self.fresh=self.zone<=self.page().area.0+0.5;}else{self.new_page();}}
    fn mark(&self,at:usize)->Mark{let p=self.out.pages.last().unwrap();Mark{zone:self.zone,held:(self.setup().columns>1).then(||Rc::new(p.clone())),pages:self.out.pages.len(),lines:p.lines.len(),boxes:p.boxes.len(),floats:p.floats.len(),col:self.col,y:self.y,gap:self.gap,kin:self.kin,fresh:self.fresh,at,section:self.section}}
    fn back(&mut self,m:&Mark){self.out.pages.truncate(m.pages);self.zone=m.zone;let p=self.out.pages.last_mut().unwrap();if let Some(h)=&m.held{*p=(**h).clone();}p.lines.truncate(m.lines);p.boxes.truncate(m.boxes);p.floats.truncate(m.floats);self.col=m.col;self.y=m.y;self.gap=m.gap;self.kin=m.kin;self.fresh=m.fresh;self.section=m.section;}
    fn objects(&self,r:Range<usize>)->Vec<(usize,Object)>{r.filter(|i|self.s.units[*i]==OBJECT).filter_map(|i|self.s.look(i).image.as_ref().and_then(|m|m.object.as_ref()).filter(|o|o.place.wrap!=INLINE).map(|o|(i,(**o).clone()))).collect()}
    fn label(&mut self,p:&Paragraph,r:&Range<usize>)->Option<Label>{
        let text=self.labels.get(&r.end)?.clone();let l=p.list_level()?.clone();let (left,first)=p.indent();let hang=-first as f32;let w=label_width(self.s,self.f,self.c,r,&text);let begin=if l.right{-hang-w}else{-hang};
        // Words begin at the indent, or behind a number that needs more room.
        let end=begin+w;let shift=match l.after{1=>end+60.0,2=>end,_ if end<=0.5&&hang>0.0=>0.0,_=>{let x=left as f32+end+30.0;p.tabs.iter().map(|t|t.at as f32).find(|t|*t>x).unwrap_or(((x/crate::text_lines::TAB_STOP).floor()+1.0)*crate::text_lines::TAB_STOP)-left as f32}};
        Some(Label{text,x:left as f32+begin,shift})}
    /// Put a paragraph; the answer names an earlier place to start again from when an object needs it.
    fn paragraph(&mut self,r:Range<usize>)->Option<usize>{
        let p=self.s.format(r.end).clone();if p.page_break_before&&!(self.fresh&&self.col==0&&self.out.pages.last().is_some_and(|p|p.lines.is_empty())){self.new_page();}
        let label=self.label(&p,&r);let text=self.c.get(self.f,self.s,r.clone());let floats=self.objects(r.clone());let mut from=0;let mut first=true;let mut turned=0;
        loop{
            let start=if first{if self.fresh&&self.out.pages.len()>1&&!p.page_break_before{self.y}else if self.kin!=0&&self.kin==p.kin{self.y}else{self.y+self.gap.max(p.spacing.before as f32)}}else{self.y};
            let (l,w)=(self.left(),self.width());let known=self.page().floats.len();
            if first{let page=self.out.pages.len()-1;for (at,o) in &floats{let place=stand(o,self.setup(),l,start);let f=Float{at:*at,place,wrap:o.place.wrap};
                if let Some((was,_))=self.early.get(at){if *was==page{continue;}// It moved after all: leave the text where it is.
                    let was=*was;self.early.remove(at);return Some(was);}
                // Text that already stands where the object goes has to make room for it.
                if f.wrap==AROUND&&!self.tried.contains(at)&&self.out.pages[page].lines.iter().any(|v|{let e=v.x+v.row.w;v.top<place[3]&&v.bottom>place[1]&&v.x<place[2]+BESIDE&&e>place[0]-BESIDE}){self.tried.insert(*at);self.early.insert(*at,(page,f));return Some(page);}
                self.page().floats.push(f);}}
            let bottom=self.bottom();let block=self.page().floats.clone();let all=lines(&text,&p,r.start,from,l,l+w,start,bottom,&block,label.clone());
            // Parts of one line stand beside each other and stay together.
            let mut ends:Vec<usize>=vec![];for i in 0..all.len(){if i+1==all.len()||all[i+1].top>all[i].top{ends.push(i+1);}}
            let mut fit=ends.iter().take_while(|e|all[**e-1].bottom<=bottom+0.5).count();let total=ends.len();let ended=all.last().is_none_or(|v|v.row.units.end>=text.len());
            if fit<total{
                if p.keep&2!=0&&!self.fresh&&first{fit=0;}
                // No single first or last line on a page of its own.
                if total-fit==1&&ended&&total>1{fit-=(fit>0) as usize;}if fit==1&&first&&total>1{fit=0;}
                if fit==0&&self.fresh{fit=ends.iter().take_while(|e|all[**e-1].bottom<=bottom+0.5).count().max(1);}
            }
            if fit==0{turned+=1;self.page().floats.truncate(known);self.next();if turned>6{return None;}continue;}
            let count=ends[fit-1];let broke=all[count-1].row.units.end>0&&text.units.get(all[count-1].row.units.end-1)==Some(&PAGE)&&!all[count-1].row.units.is_empty();self.y=all[count-1].bottom;from=all[count-1].row.units.end;self.fresh=false;let more=count<all.len();
            self.page().lines.extend(all.into_iter().take(count));first=false;turned=0;
            if broke{if self.out.pages.len()<MOST_PAGES{self.new_page();}if from>=text.len()&&r.end<self.s.len(){break;}continue;}
            if from>=text.len()&&!more{break;}if self.out.pages.len()>=MOST_PAGES{break;}self.next();
        }self.gap=p.spacing.after as f32;self.kin=p.kin;None
    }
    /// Contents of one cell, counted from its own top.
    fn cell(&mut self,r:Range<usize>,left:f32,right:f32,look:CellLook)->Cell{
        let mut c=Cell{lines:vec![],floats:vec![],look,left,right,mark:r.end,from:0.0,done:0,high:0.0};let mut y=0.0;let mut gap=0.0f32;let mut at=r.start;let mut kin=0;
        loop{let q=self.s.para_at(at);let p=self.s.format(q.end).clone();let label=self.label(&p,&q);let near=kin!=0&&kin==p.kin;kin=p.kin;let text=self.c.get(self.f,self.s,q.clone());y+=if q.start==r.start{p.spacing.before as f32}else if near{0.0}else{gap.max(p.spacing.before as f32)};
            let (l,z)=(left+CELL_PAD,(right-CELL_PAD).max(left+CELL_PAD+240.0));for (at,o) in self.objects(q.clone()){let (w,h)=(o.w as f32,o.h as f32);let free=(z-l-w).max(0.0);let x=match o.place.halign{2=>l+free/2.0,3=>z-w,1=>l,_=>if o.place.hrel==2{l+o.place.x as f32}else{l}};let t=if o.place.vrel==2{y+o.place.y as f32}else{y};c.floats.push(Float{at,place:[x,t,x+w,t+h],wrap:o.place.wrap});}
            let mut from=0;loop{let v=lines(&text,&p,q.start,from,l,z,y,f32::MAX,&c.floats,label.clone());y=v.last().map_or(y,|v|v.bottom);from=v.last().map_or(text.len(),|v|v.row.units.end);c.lines.extend(v);if from>=text.len(){break;}}
            gap=p.spacing.after as f32;if q.end>=r.end{break;}at=q.end+1;}
        c.high=c.floats.iter().filter(|f|f.wrap==AROUND).map(|f|f.place[3]).fold(y+gap,f32::max);c
    }
    fn row(&mut self,at:usize,left:f32)->Vec<Cell>{let look=self.s.row(at).clone();let mut x=left;let mut i=at+2;look.cells.iter().map(|(w,l)|{let end=(i..).find(|k|self.s.units[*k]==CELL).unwrap();let c=self.cell(i..end,x,x+*w as f32,*l);x+=*w as f32;i=end+1;c}).collect()}
    /// As much of a row as fits above `bottom`. True when nothing is left of it.
    fn put_row(&mut self,cells:&mut [Cell],high:f32,bottom:f32,again:bool)->bool{
        let top=self.y;let room=bottom-top;let whole=high<=room+0.5;let mut lowest=0.0f32;let mut all=true;
        for c in cells.iter_mut(){let begin=c.done;let shift=top-c.from;let mut n=c.done;while n<c.lines.len()&&(whole||c.lines[n].bottom+shift<=bottom+0.5){n+=1;}
            let slack=if whole&&c.from==0.0&&c.look.down==0{(high-c.high).max(0.0)*[0.0,0.5,1.0][c.look.valign.min(2) as usize]}else{0.0};let mut v:Vec<Line>=c.lines[begin..n].to_vec();for l in &mut v{l.top+=shift+slack;l.base+=shift+slack;l.bottom+=shift+slack;l.again=again;lowest=lowest.max(l.bottom-top);}
            let (a,z)=(c.from,c.lines.get(n).map_or(f32::MAX,|l|l.top));let fl:Vec<Float>=c.floats.iter().filter(|f|f.place[1]>=a&&f.place[1]<z||begin==0&&f.place[1]<a).cloned().map(|mut f|{f.place[1]+=shift+slack;f.place[3]+=shift+slack;f}).collect();
            let p=self.out.pages.last_mut().unwrap();p.lines.extend(v);if !again{p.floats.extend(fl);}c.done=n;if n<c.lines.len(){all=false;c.from=c.lines[n].top;}}
        let h=if whole{high}else if all{high.min(room).max(lowest)}else{room};
        for c in cells.iter(){let b=Boxed{at:[c.left,top,c.right,top+h],look:c.look,mark:c.mark,again};self.page().boxes.push(b);}self.y=top+h;self.fresh=false;all
    }
    /// A table from its first row on; gives the place behind it.
    fn table(&mut self,at:usize)->usize{
        self.y+=self.gap;self.gap=0.0;self.kin=0;let mut rows=vec![];let mut i=at;while i<self.s.len()&&self.s.units[i]==ROW{rows.push(i);i=self.s.row_end(i);}let end=i;
        let heads=rows.iter().take_while(|r|self.s.row(**r).head).count();let heads=if heads==rows.len(){0}else{heads};let mut n=0;
        while n<rows.len(){
            // Cells merged downwards make their rows one group.
            let mut to=n+1;while to<rows.len()&&self.s.row(rows[to]).cells.iter().any(|c|c.1.down==2){to+=1;}
            let left=self.left();let mut group:Vec<Vec<Cell>>=rows[n..to].iter().map(|r|self.row(*r,left)).collect();let mut high:Vec<f32>=group.iter().map(|r|r.iter().filter(|c|c.look.down==0||to-n==1).map(|c|c.high).fold(240.0,f32::max)).collect();
            for r in 0..group.len(){for c in 0..group[r].len(){if group[r][c].look.down==1&&to-n>1{let x=group[r][c].left;let mut last=r;while last+1<group.len()&&group[last+1].iter().any(|q|q.look.down==2&&(q.left-x).abs()<60.0){last+=1;}let had:f32=high[r..=last].iter().sum();let want=group[r][c].high;if want>had{high[last]+=want-had;}}}}
            let total:f32=high.iter().sum();let tall=self.bottom()-self.setup().top as f32;let above:f32=if heads>0&&n>=heads{(0..heads).map(|h|self.row(rows[h],left).iter().map(|c|c.high).fold(240.0,f32::max)).sum()}else{0.0};let repeat=above>0.0&&above<tall/2.0;
            if total>self.bottom()-self.y&&total<=tall-if repeat{above}else{0.0}&&!self.fresh{self.next();self.heading(&rows[..heads],repeat);}
            else if self.fresh&&n>0{self.heading(&rows[..heads],repeat);}
            if to-n>1&&total>self.bottom()-self.y{// Too tall for one page: every row then keeps its own contents.
                for (h,r) in high.iter_mut().zip(&group){*h=r.iter().map(|c|c.high).fold(240.0,f32::max);}}
            for (k,cells) in group.iter_mut().enumerate(){let mut left_over=high[k];let mut guard=0;
                loop{let bottom=self.bottom();let fits=left_over<=bottom-self.y+0.5;let any=cells.iter().any(|c|c.lines.get(c.done).is_some_and(|l|l.bottom-c.from<=bottom-self.y+0.5));
                    if !fits&&!any&&!self.fresh&&guard==0{guard=1;self.next();self.heading(&rows[..heads],repeat);continue;}
                    let limit=if !fits&&!any{f32::MAX}else{bottom};if self.put_row(cells,left_over,limit,false){break;}guard=0;
                    left_over=cells.iter().map(|c|c.lines.last().filter(|_|c.done<c.lines.len()).map_or(0.0,|l|l.bottom-c.from)).fold(240.0,f32::max);if self.out.pages.len()>=MOST_PAGES{break;}self.next();self.heading(&rows[..heads],repeat);}}
            n=to;
        }end
    }
    fn heading(&mut self,rows:&[usize],on:bool){if !on||!self.fresh{return;}let left=self.left();for r in rows{let mut c=self.row(*r,left);let h=c.iter().map(|c|c.high).fold(240.0,f32::max);self.put_row(&mut c,h,f32::MAX,true);}}
    /// Begin another part of the document.
    fn part(&mut self,section:usize){
        let old=self.setup();let blank=self.out.pages.last().is_some_and(|p|p.lines.is_empty()&&p.boxes.is_empty());let p=self.sections[section].setup;
        if p.start==1&&(p.width,p.height)==(old.width,old.height)&&!blank{
            self.even(old);let zone=self.zone;let page=self.page();let low=page.lines.iter().map(|l|l.bottom).chain(page.boxes.iter().map(|b|b.at[3])).fold(zone,f32::max);self.section=section;self.col=0;self.zone=low;self.y=low;self.fresh=false;return;
        }
        self.section=section;self.opens=true;if blank{self.out.pages.pop();}self.new_page();
        // The first page is odd; a page may have to stay empty.
        if matches!(p.start,2|3)&&self.out.pages.len()%2!=(p.start==3) as usize{self.new_page();}
    }
    /// Columns that end above another part get the same height.
    fn even(&mut self,p:PageSetup){
        let (n,w)=columns(p);if n<2{return;}let zone=self.zone;let step=w+p.gutter as f32;let left=p.left as f32;let s=self.s;let page=self.out.pages.last_mut().unwrap();
        if page.boxes.iter().any(|b|b.at[1]>=zone-0.5)||page.floats.iter().any(|f|f.place[3]>zone){return;}
        // Lines from top to bottom, column by column, with the space above each.
        let list:Vec<usize>=(0..page.lines.len()).filter(|i|page.lines[*i].top>=zone-0.5).collect();let col=|l:&Line|(((l.x-left)/step).floor().max(0.0) as usize).min(n-1);let mut rows:Vec<(Vec<usize>,usize,f32,f32)>=vec![];let mut after=0.0f32;
        for i in list{let l=&page.lines[i];if let Some(r)=rows.last_mut()&&(page.lines[r.0[0]].top-l.top).abs()<0.5&&r.1==col(l){r.0.push(i);continue;}
            let f=s.format(l.para+l.text.len());let gap=if l.row.units.start==0{after.max(f.spacing.before as f32)}else{0.0};after=f.spacing.after as f32;rows.push((vec![i],col(l),gap,l.bottom-l.top));}
        if rows.is_empty(){return;}
        let fill=|high:f32|->Option<Vec<(usize,f32)>>{let (mut c,mut y)=(0,0.0f32);let mut v=vec![];for (k,r) in rows.iter().enumerate(){let gap=if y==0.0&&k>0{0.0}else{r.2};if y>0.0&&y+gap+r.3>high+0.5{c+=1;y=0.0;if c==n{return None;}v.push((c,0.0));y+=r.3;continue;}v.push((c,y+gap));y+=gap+r.3;}Some(v)};
        let (mut a,mut b)=(rows.iter().map(|r|r.3).fold(0.0,f32::max),rows.iter().map(|r|r.2+r.3).sum::<f32>());if fill(b).is_none(){return;}for _ in 0..24{let m=(a+b)/2.0;if fill(m).is_some(){b=m;}else{a=m;}}
        for ((c,y),r) in fill(b).unwrap().into_iter().zip(&rows){for i in &r.0{let l=&mut page.lines[*i];let d=zone+y-l.top;l.top+=d;l.base+=d;l.bottom+=d;l.x+=(c as f32-r.1 as f32)*step;}}
    }
    fn run(&mut self){
        self.new_page();let mut at=0;let n=self.s.len();let mut starts:Vec<Mark>=vec![self.mark(0)];let mut chain:Option<Mark>=None;let mut guard=0;
        loop{
            let mut section=self.section;while section+1<self.sections.len()&&at>=self.sections[section].end{section+=1;}if section!=self.section{self.part(section);}
            if self.pushed.contains(&at)&&!self.fresh{self.next();}
            let mark=self.mark(at);let table=self.s.units.get(at)==Some(&ROW);let pages=self.out.pages.len();let (page,col)=(pages-1,self.col);
            let next=if table{self.table(at)}else{let r=self.s.para_at(at);
                if let Some(back)=self.paragraph(r.clone()){guard+=1;let i=starts.iter().rposition(|m|m.pages<=back+1).unwrap_or(0);starts.truncate(i+1);let m=starts[i].clone();self.back(&m);chain=None;at=m.at;
                    // What is known now belongs on the page from its beginning.
                    if m.pages==back+1{let p=self.out.pages.last_mut().unwrap();p.floats.retain(|f|f.at<at);let extra:Vec<Float>=self.early.values().filter(|v|v.0==back&&v.1.at>=at).map(|v|v.1.clone()).collect();p.floats.extend(extra);}if guard>200{self.tried.extend(0..0);}continue;}r.end+1};
            // A paragraph that stays with the next one follows it to the next page.
            if let Some(m)=&chain{let begins=self.out.pages.iter().enumerate().skip(page).find_map(|(i,p)|p.lines.iter().find(|l|l.para>=at&&!l.again).map(|_|i));let moved=begins.is_some_and(|b|b!=page)||self.col!=col&&self.out.pages.len()==pages&&self.out.pages[page].lines.iter().find(|l|l.para>=at&&!l.again).is_some_and(|l|l.x>=self.left());
                if moved&&!m.fresh&&!self.pushed.contains(&m.at){let m=m.clone();self.pushed.insert(m.at);self.back(&m);starts.retain(|s|s.at<=m.at);chain=None;at=m.at;continue;}}
            let keep=!table&&self.s.format(self.s.para_at(at).end).keep&4!=0;if keep{if chain.is_none(){chain=Some(mark);}}else{chain=None;}
            if self.out.pages.len()>pages{let m=self.mark(next);starts.push(m);if starts.len()>64{starts.remove(0);}}
            if next>n||next==n&&n>0&&table||self.out.pages.len()>=MOST_PAGES{if next==n&&table{let r=n..n;self.paragraph(r);}break;}at=next;
        }
    }
}
/// Bullets and numbers of the whole text, by the place where their paragraph ends.
pub fn labels(s:&Store)->HashMap<usize,Rc<str>>{let mut out=HashMap::new();if !s.has_lists(){return out;}let mut c=crate::docx::lists::Counter::default();
    for i in 0..=s.len(){match s.units.get(i){Some(&ROW)=>{c.next(None);}Some(&CELL)=>{if let Some(t)=c.next(Some(s.format(i))){out.insert(i,t.into());}c.next(None);}Some(&PARA) if i>0&&matches!(s.units[i-1],ROW|ROW_END)=>{},Some(&PARA)|None=>{if let Some(t)=c.next(Some(s.format(i))){out.insert(i,t.into());}}_=>{}}}out}
/// A bullet or number looks like the first letter behind it.
pub fn label_look(s:&Store,r:&Range<usize>)->crate::docx::Style{let mut st=(**s.look(if r.is_empty(){r.end.min(s.len().saturating_sub(1))}else{r.start})).clone();st.image=None;st.link=None;st.field=None;st.underline=false;st.strike=false;st.background=None;st}
fn label_width(s:&Store,f:&mut Shaper,c:&mut Cache,r:&Range<usize>,t:&Rc<str>)->f32{let l=label_look(s,r);if c.marks.len()>4000{c.marks.clear();}*c.marks.entry((t.clone(),l.font.clone(),l.size,l.bold,l.italic)).or_insert_with(||{let mut small=Store::default();small.insert(0,&t.encode_utf16().collect::<Vec<_>>(),l);f.shape(&small,0..small.len()).fill(0,1e6,0.0,true,&Stops::default()).map_or(0.0,|r|r.w)})}
/// The whole document on pages.
pub fn layout(s:&Store,sections:&[Section],f:&mut Shaper,c:&mut Cache)->Pages{let mut v=Flow{s,f,c,sections,out:Pages::default(),col:0,y:0.0,zone:0.0,gap:0.0,kin:0,fresh:true,section:0,opens:true,labels:labels(s),pushed:HashSet::new(),early:HashMap::new(),tried:HashSet::new()};v.run();let out=v.out;c.clean();out}
impl Pages{
    /// The line that holds a place in the text: page and number on it.
    pub fn find(&self,at:usize)->Option<(usize,usize)>{let mut best:Option<(usize,usize,usize)>=None;for (i,p) in self.pages.iter().enumerate(){for (k,l) in p.lines.iter().enumerate().filter(|v|!v.1.again){let (a,b)=(l.para+l.row.units.start,l.para+l.row.units.end);if a<=at&&(at<b||at==b&&b==l.para+l.text.len()){let full=(at<b) as usize;if best.is_none_or(|v|full>=v.2){best=Some((i,k,full));}}}}best.map(|v|(v.0,v.1))}
    /// Page, distance from the left, top and bottom of the cursor.
    pub fn caret(&self,at:usize)->Option<(usize,f32,f32,f32)>{let (p,k)=self.find(at)?;let l=&self.pages[p].lines[k];Some((p,l.x+l.text.x_of(&l.row,at-l.para),l.base-l.row.up,l.base+l.row.down))}
    /// The cursor place nearest to a point on a page.
    pub fn hit(&self,page:usize,x:f32,y:f32)->Option<usize>{let p=self.pages.get(page)?;
        // Inside a cell only its own lines count.
        let cell=p.boxes.iter().find(|b|!b.again&&x>=b.at[0]&&x<b.at[2]&&y>=b.at[1]&&y<b.at[3]);let far=|l:&&Line|{let dy=(l.top-y).max(y-l.bottom).max(0.0);let dx=(l.x-x).max(x-l.x-l.row.w).max(0.0);let out=cell.is_some_and(|b|!(l.x>=b.at[0]&&l.x<=b.at[2]&&l.top>=b.at[1]-1.0&&l.bottom<=b.at[3]+1.0));(out as u8 as f32)*1e6+dy*20.0+dx};
        let l=p.lines.iter().filter(|l|!l.again).min_by(|a,b|far(a).total_cmp(&far(b)))?;Some(l.para+l.text.at_x(&l.row,x-l.x))}
    /// First unit of every page.
    pub fn starts(&self)->Vec<usize>{let mut next=None;let mut v:Vec<usize>=self.pages.iter().rev().map(|p|{next=p.lines.iter().filter(|l|!l.again).map(|l|l.para+l.row.units.start).min().or(next);next.unwrap_or(0)}).collect();v.reverse();v}
}
#[cfg(test)]mod tests{use super::*;use crate::{docx::{Document,Image,Run,Style,Table},objects::{Kind,Place,Shape}};
fn lay(s:&Store,sections:&[Section])->Pages{let p=layout(s,sections,&mut Shaper::default(),&mut Cache::default());whole(s,&p);p}
/// Every unit stands exactly once on the pages, apart from the marks.
fn whole(s:&Store,p:&Pages){let mut seen=vec![0u8;s.len()+1];for l in p.pages.iter().flat_map(|p|&p.lines).filter(|l|!l.again){for u in l.row.units.clone(){seen[l.para+u]+=1;}}for (i,u) in s.units.iter().enumerate(){let mark=matches!(*u,PARA|ROW|ROW_END|CELL);assert_eq!(seen[i],!mark as u8,"unit {i} ({u}) of {}",s.len());}
    let mut i=0;while i<=s.len(){if !matches!(s.units.get(i),Some(&ROW))&&!(i>0&&matches!(s.units[i-1],ROW|ROW_END))&&s.units.get(i)!=Some(&ROW_END){assert!(p.caret(i).is_some(),"cursor at {i}");}i+=1;}}
fn one()->Vec<Section>{vec![Section{end:usize::MAX,setup:PageSetup::default(),..Default::default()}]}
fn text(n:usize)->String{(0..n).map(|i|format!("Paragraph {i} with some words that fill a line and then a little more of the next one, as usual.")).collect::<Vec<_>>().join("\n")}
fn object(wrap:u8,w:i32,h:i32,x:i32,y:i32,rel:u8)->Run{let mut o=Object::new(w,h,Kind::Shape(Shape::named("rect")));o.place=Place{wrap,x,y,hrel:1,vrel:rel,..Place::default()};Run{text:"\u{fffc}".into(),style:Style{image:Some(Image{width:w,height:h,object:Some(o.into()),..blank()}),..Style::default()}}}
fn blank()->Image{Image{png:vec![].into(),width:0,height:0,object:None}}
fn apart(p:&Pages){for p in &p.pages{for f in p.floats.iter().filter(|f|f.wrap==AROUND){for l in &p.lines{let words=l.row.w>0.0;assert!(!words||l.bottom<=f.place[1]+1.0||l.top>=f.place[3]-1.0||l.x+l.row.w<=f.place[0]+1.0||l.x>=f.place[2]-1.0,"text under the object: {} {} {} {:?}",l.x,l.row.w,l.top,f.place);}}}}
#[test]fn pages_fill_and_nothing_is_lost(){let s=Store::load(&Document::from_text(&text(120)));let p=lay(&s,&one());assert!(p.pages.len()>2);for q in &p.pages{for l in &q.lines{assert!(l.top>=1439.0&&l.bottom<=(16838-1440) as f32+1.0);}}let st=p.starts();assert!(st.windows(2).all(|w|w[0]<w[1]));
    for i in [0,5,300,2000,s.len()]{let (pg,x,a,b)=p.caret(i).unwrap();assert_eq!(p.hit(pg,x,(a+b)/2.0),Some(i));}}
#[test]fn words_stand_beside_an_object_and_never_under_it(){for x in [0,3000,6500]{for rel in [2u8,1]{let mut d=Document::from_text(&text(30));d.paragraphs[4].runs.insert(0,object(AROUND,2400,2600,x,if rel==1{900}else{300},rel));let s=Store::load(&d);let p=lay(&s,&one());apart(&p);let f=p.pages.iter().flat_map(|p|&p.floats).find(|f|f.wrap==AROUND).unwrap().clone();let page=p.pages.iter().find(|p|!p.floats.is_empty()).unwrap();assert_eq!(page.floats.len(),1);
        let beside:Vec<&Line>=page.lines.iter().filter(|l|l.top<f.place[3]&&l.bottom>f.place[1]).collect();assert!(beside.len()>5,"text uses the room beside it ({x} {rel}): {}",beside.len());if x==3000{let split=beside.iter().filter(|l|l.x>f.place[2]).count();assert!(split>3,"both sides");}}}}
#[test]fn a_section_has_its_own_paper(){let s=Store::load(&Document::from_text(&text(60)));let cut=s.para_at(s.len()/2).end+1;let wide=PageSetup{width:16838,height:11906,..PageSetup::default()};let p=lay(&s,&[Section{end:cut,setup:PageSetup::default(),..Default::default()},Section{end:usize::MAX,setup:wide,..Default::default()}]);let first=p.find(cut).unwrap();assert_eq!(first.1,0,"the section begins a page");for (i,q) in p.pages.iter().enumerate(){assert_eq!(q.setup.width>q.setup.height,i>=first.0);}}
#[test]fn columns_are_filled_one_after_the_other(){let s=Store::load(&Document::from_text(&text(60)));let set=PageSetup{columns:2,..PageSetup::default()};let p=lay(&s,&[Section{end:usize::MAX,setup:set,..Default::default()}]);let xs:HashSet<i32>=p.pages[0].lines.iter().map(|l|l.x as i32).collect();assert_eq!(xs.len(),2);}
#[test]fn heading_rows_come_again_and_long_rows_are_divided(){let mut d=Document::from_text("Before\nAfter");let mut t=Table::blank(1,60,3,9000);for (i,r) in t.rows.iter_mut().enumerate(){for c in &mut r.cells{c.paragraphs=Document::from_text(&format!("Row {i}\nsecond line")).paragraphs;}}t.rows[30].cells[1].paragraphs=Document::from_text(&text(70)).paragraphs;d.tables.push(t);let mut s=Store::load(&d);let row=(0..s.len()).find(|i|s.units[*i]==ROW).unwrap();let mut l=(**s.row(row)).clone();l.head=true;s.set_row(row,l);
    let p=lay(&s,&one());assert!(p.pages.len()>3);for (i,q) in p.pages.iter().enumerate().skip(1){if q.boxes.is_empty(){continue;}assert!(q.boxes[0].again,"page {i} begins with the heading");assert_eq!(q.lines.iter().filter(|l|l.again).count(),6);for b in &q.boxes{assert!(b.at[3]<=(16838-1440) as f32+1.0,"{:?}",b.at);}}}
#[test]fn a_heading_follows_its_text(){for n in 20..60{let mut d=Document::from_text(&(0..n).map(|i|format!("Line {i}")).chain(["Heading".into(),"Text below it".into()]).collect::<Vec<_>>().join("\n"));d.paragraphs[n].keep=4;let s=Store::load(&d);let p=lay(&s,&one());let h=s.len()-"Heading\rText below it".len();assert_eq!(p.find(h).unwrap().0,p.find(s.len()).unwrap().0,"{n}");}}
#[test]fn page_breaks_begin_a_page(){let mut d=Document::from_text("One\nTwo\nThree\nFour");d.paragraphs[2].page_break_before=true;let mut s=Store::load(&d);s.insert(1,&[PAGE],Style::default());let p=lay(&s,&one());assert_eq!(p.pages.len(),3);let mut s=Store::load(&Document::from_text("One\nTwo"));s.insert(3,&[PAGE],Style::default());let p=lay(&s,&one());assert_eq!(p.starts(),[0,5]);}
#[test]fn any_document_finds_its_pages(){let mut seed=7u64;let mut dice=|n:usize|{seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((seed>>33) as usize)%n};for round in 0..60{let mut d=Document::from_text(&text(3+dice(40)));for p in &mut d.paragraphs{p.keep=[0,0,2,4,6][dice(5)];p.spacing.before=dice(3) as i32*200;p.spacing.after=dice(3) as i32*150;p.align=[Align::Left,Align::Justify,Align::Center,Align::Right][dice(4)];if dice(25)==0{p.page_break_before=true;}if dice(5)==0{p.runs[0].style.size=16+dice(80) as u16;}if dice(9)==0{p.runs.clear();}if dice(6)==0{let r=object([AROUND,AROUND,1,2][dice(4)],600+dice(6000) as i32,400+dice(5000) as i32,dice(7000) as i32-300,dice(4000) as i32-300,[0,1,2][dice(3)]);p.runs.insert(0,r);}}
    for _ in 0..dice(3){let at=dice(d.paragraphs.len());if d.tables.last().is_none_or(|t|t.at<at){let mut t=Table::blank(at,1+dice(12),1+dice(4),8000);for (i,r) in t.rows.iter_mut().enumerate(){for (k,c) in r.cells.iter_mut().enumerate(){c.paragraphs=Document::from_text(&text(1+dice(4))).paragraphs;if k==0{c.look.down=if i%3==0{1}else{2};}c.look.valign=dice(3) as u8;}}d.tables.push(t);}}
    let s=Store::load(&d);let set=PageSetup{columns:1+dice(3) as u8,..PageSetup::default()};let began=std::time::Instant::now();let p=lay(&s,&[Section{end:s.len()/2,setup:set,..Default::default()},Section{end:usize::MAX,setup:PageSetup::default(),..Default::default()}]);assert!(p.pages.len()<400,"round {round}: {} pages",p.pages.len());assert!(began.elapsed().as_secs()<5,"round {round}");}}
#[test]fn a_long_document_is_quick(){let s=Store::load(&Document::from_text(&text(5000)));let (mut f,mut c)=(Shaper::default(),Cache::default());let t=std::time::Instant::now();let p=layout(&s,&one(),&mut f,&mut c);let first=t.elapsed();let mut s=s;s.insert(100,&[65],Style::default());let t=std::time::Instant::now();layout(&s,&one(),&mut f,&mut c);eprintln!("{} pages: first {first:?}, after a letter {:?}",p.pages.len(),t.elapsed());}
fn parted(d:&Document,last:PageSetup)->(Store,Pages){let s=Store::load(d);let v:Vec<Section>=s.parts_of().into_iter().map(|(end,setup)|Section{end,setup,..Default::default()}).chain(Some(Section{end:usize::MAX,setup:last,..Default::default()})).collect();let p=lay(&s,&v);(s,p)}
#[test]fn parts_have_their_own_paper(){
    let a4=PageSetup::default();let wide=PageSetup{width:16838,height:11906,..a4};let mut d=Document::from_text("Upright\nLandscape\nUpright again");d.paragraphs[0].section=Some(a4);d.paragraphs[1].section=Some(wide);
    let (_,p)=parted(&d,a4);assert_eq!(p.pages.iter().map(|p|p.setup.width).collect::<Vec<_>>(),[11906,16838,11906]);assert_eq!(p.starts(),[0,8,18]);
    // Odd and even beginnings leave a page empty when they have to.
    let (_,p)=parted(&d,PageSetup{start:2,..a4});assert_eq!(p.pages.len(),4);assert!(p.pages[2].lines.is_empty());assert_eq!(p.starts(),[0,8,18,18]);
    let (_,p)=parted(&d,PageSetup{start:3,..a4});assert_eq!(p.pages.len(),3);
    // Another paper cannot begin on the same page.
    d.paragraphs[1].section=Some(PageSetup{start:1,..wide});assert_eq!(parted(&d,a4).1.pages.len(),3);
}
#[test]fn columns_in_the_middle_of_a_page_are_even(){
    let a4=PageSetup::default();let two=PageSetup{columns:2,start:1,..a4};let mut d=Document::from_text(&format!("Title\n{}\nAfter the columns",text(7)));d.paragraphs[0].section=Some(a4);d.paragraphs[7].section=Some(two);
    let (s,p)=parted(&d,PageSetup{start:1,..a4});assert_eq!(p.pages.len(),1);let l=&p.pages[0].lines;let first=&l[0];let last=l.last().unwrap();assert_eq!(last.para,s.len()-17);
    let (left,right):(Vec<_>,Vec<_>)=l[1..l.len()-1].iter().partition(|v|v.x<a4.width as f32/2.0);assert!(!right.is_empty());let low=|v:&[&Line]|v.iter().map(|l|l.bottom).fold(0.0f32,f32::max);let high=|v:&[&Line]|v.iter().map(|l|l.top).fold(f32::MAX,f32::min);
    assert!((high(&left)-first.bottom).abs()<1.0&&(high(&right)-first.bottom).abs()<1.0);assert!((low(&left)-low(&right)).abs()<=(left[0].bottom-left[0].top)*1.5,"{} {}",low(&left),low(&right));assert!(last.top>=low(&left)-0.5&&last.x<a4.left as f32+1.0);
    // Reading order goes down the first column and then down the second.
    let order=|v:&[&Line]|v.windows(2).all(|w|w[0].para+w[0].row.units.start<w[1].para+w[1].row.units.start&&w[0].top<w[1].top);assert!(order(&left)&&order(&right));assert!(left.last().unwrap().para<=right[0].para);
    // More than fits on the page goes on over the next ones, and nothing gets lost.
    let mut d=Document::from_text(&format!("Title\n{}\nAfter",text(60)));d.paragraphs[0].section=Some(a4);d.paragraphs[60].section=Some(two);let (_,p)=parted(&d,PageSetup{start:1,..a4});assert!(p.pages.len()>1);
}
}

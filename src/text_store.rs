//! The text of a document with its formatting, as one row of UTF-16 units.
//! Tables use the marks 65529 13 (row begins), 7 (cell ends) and 65531 13 (row ends),
//! a paragraph ends with 13, and an object is 65532. The last paragraph has no mark.
use crate::docx::{self,Cell,CellLook,Document,Paragraph,Row,Run,Style,Table};
use std::{ops::Range,sync::Arc};
pub const ROW:u16=65529;pub const ROW_END:u16=65531;pub const CELL:u16=7;pub const PARA:u16=13;pub const OBJECT:u16=65532;pub const LINE:u16=11;pub const PAGE:u16=12;
/// Whether a unit holds the table together.
pub fn frame(u:u16)->bool{matches!(u,ROW|ROW_END|CELL)}
/// Widths and looks of the cells of one row.
#[derive(Clone,Debug,PartialEq,Eq,Default)]pub struct RowLook{pub cells:Vec<(i32,CellLook)>,/// Repeated on top of every page that the table reaches.
    pub head:bool}
/// A stretch of text that can be put anywhere.
#[derive(Clone,Debug,Default,PartialEq)]pub struct Piece{pub units:Vec<u16>,looks:Vec<u32>,paras:Vec<u32>}
#[derive(Clone,Debug)]struct Change{at:usize,old:Piece,new:Piece,tail:Option<(u32,u32)>}
#[derive(Clone,Debug,Default)]struct Step{list:Vec<Change>,before:(usize,usize),after:(usize,usize),typing:bool}
#[derive(Clone,Debug)]pub struct Store{
    pub units:Vec<u16>,looks:Vec<u32>,/// Paragraph format at each 13 and 7, row format at each 65529.
    paras:Vec<u32>,tail:u32,/// The document ends with a table and has no paragraph after it.
    bare:bool,styles:Vec<Arc<Style>>,formats:Vec<Arc<Paragraph>>,rows:Vec<Arc<RowLook>>,
    undo:Vec<Step>,redo:Vec<Step>,open:usize,/// Counts every change, for caches.
    pub version:u64}
impl Default for Store{fn default()->Self{Self{units:vec![],looks:vec![],paras:vec![],tail:0,bare:false,styles:vec![Arc::new(Style::default())],formats:vec![Arc::new(Paragraph::default())],rows:vec![],undo:vec![],redo:vec![],open:0,version:0}}}
fn intern<T:PartialEq>(list:&mut Vec<Arc<T>>,v:T)->u32{if let Some(i)=list.iter().rposition(|s|**s==v){return i as u32;}list.push(Arc::new(v));(list.len()-1) as u32}
impl Store{
    pub fn len(&self)->usize{self.units.len()}
    /// Changes whenever the text or the look of a stretch does.
    pub fn print(&self,r:Range<usize>)->u64{use std::hash::{Hash,Hasher};let mut h=std::collections::hash_map::DefaultHasher::new();self.units[r.clone()].hash(&mut h);self.looks[r.start..(r.end+1).min(self.len())].hash(&mut h);h.finish()}
    pub fn look(&self,at:usize)->&Arc<Style>{&self.styles[self.looks.get(at).copied().unwrap_or_else(||self.looks.last().copied().unwrap_or(0)) as usize]}
    /// Where the look that begins at `at` ends, not beyond `to`.
    pub fn look_end(&self,at:usize,to:usize)->usize{let id=self.looks[at];self.looks[at..to].iter().position(|v|*v!=id).map_or(to,|n|at+n)}
    /// Paragraph around a place: from its first unit to its mark.
    pub fn para_at(&self,at:usize)->Range<usize>{let at=at.min(self.len());let from=self.units[..at].iter().rposition(|u|*u==PARA||frame(*u)).map_or(0,|i|i+1);let to=(at..self.len()).find(|i|self.units[*i]==PARA||frame(self.units[*i])).unwrap_or(self.len());from..to}
    pub fn format(&self,mark:usize)->&Arc<Paragraph>{// A row mark holds the number of its row instead.
        &self.formats[if self.units.get(mark).is_some_and(|u|matches!(*u,ROW|ROW_END)){0}else if mark<self.len(){self.paras[mark]}else{self.tail} as usize]}
    pub fn row(&self,mark:usize)->&Arc<RowLook>{&self.rows[self.paras[mark] as usize]}
    fn cut(&self,r:Range<usize>)->Piece{Piece{units:self.units[r.clone()].to_vec(),looks:self.looks[r.clone()].to_vec(),paras:self.paras[r].to_vec()}}
    fn splice(&mut self,at:usize,gone:usize,p:&Piece){self.units.splice(at..at+gone,p.units.iter().copied());self.looks.splice(at..at+gone,p.looks.iter().copied());self.paras.splice(at..at+gone,p.paras.iter().copied());self.version+=1;}
    fn record(&mut self,c:Change){self.redo.clear();if self.open==0{self.undo.push(Step{list:vec![c],..Step::default()});}else if let Some(s)=self.undo.last_mut(){s.list.push(c);}if self.undo.len()>400{self.undo.remove(0);}}
    fn change(&mut self,r:Range<usize>,new:Piece){if r.is_empty()&&new.units.is_empty(){return;}let old=self.cut(r.clone());if old==new{return;}self.splice(r.start,r.len(),&new);self.record(Change{at:r.start,old,new,tail:None});}
    // ---- steps that are taken back together
    /// Typing directly after typing joins the same step until a word ends.
    pub fn begin(&mut self,sel:(usize,usize),typing:bool){self.open+=1;if self.open>1{return;}
        if typing&&self.redo.is_empty()&&self.undo.last().is_some_and(|s|s.typing&&s.after==sel){return;}self.undo.push(Step{before:sel,typing,..Step::default()});}
    pub fn end(&mut self,sel:(usize,usize)){self.open=self.open.saturating_sub(1);if self.open==0{if let Some(s)=self.undo.last_mut(){s.after=sel;}if self.undo.last().is_some_and(|s|s.list.is_empty()){self.undo.pop();}}}
    /// The number of a paragraph's format; formats are never changed once they exist.
    pub fn format_id(&self,mark:usize)->u32{if mark<self.len(){self.paras[mark]}else{self.tail}}
    /// Everything new, as one change that can be taken back.
    pub fn refill(&mut self,d:&Document){let (p,tail)=self.piece(d,true);let n=self.len();self.change(0..n,p);let id=intern(&mut self.formats,tail.unwrap_or_default());let old=self.tail;if id!=old{self.tail=id;self.version+=1;let at=self.len();self.record(Change{at,old:Piece::default(),new:Piece::default(),tail:Some((old,id))});}}
    pub fn has_lists(&self)->bool{self.formats.iter().any(|f|f.list!=docx::ListKind::None)}
    pub fn has_fields(&self)->bool{self.styles.iter().any(|s|s.field.is_some())}
    /// Make the last step part of the one before it.
    pub fn join(&mut self){if self.undo.len()>1&&self.open==0{let s=self.undo.pop().unwrap();let l=self.undo.last_mut().unwrap();l.list.extend(s.list);l.typing=false;}}
    pub fn seal(&mut self){if let Some(s)=self.undo.last_mut(){s.typing=false;}}
    pub fn forget(&mut self){self.undo.clear();self.redo.clear();}
    pub fn can(&self)->(bool,bool){(!self.undo.is_empty(),!self.redo.is_empty())}
    pub fn undo(&mut self)->Option<(usize,usize)>{let s=self.undo.pop()?;for c in s.list.iter().rev(){self.splice(c.at,c.new.units.len(),&c.old);if let Some((a,_))=c.tail{self.tail=a;}}let r=s.before;self.redo.push(s);Some(r)}
    pub fn redo(&mut self)->Option<(usize,usize)>{let s=self.redo.pop()?;for c in &s.list{self.splice(c.at,c.old.units.len(),&c.new);if let Some((_,b))=c.tail{self.tail=b;}}let r=s.after;self.undo.push(s);Some(r)}
    // ---- text
    /// What may be removed of a range: whole rows, or only the words when a table is touched in part.
    fn parts(&self,r:Range<usize>)->Vec<Range<usize>>{
        let mut out:Vec<Range<usize>>=vec![];let mut push=|a:usize,b:usize|{if a<b{match out.last_mut(){Some(l) if l.end==a=>l.end=b,_=>out.push(a..b)}}};let mut i=r.start;
        while i<r.end{
            if self.units[i]==ROW{let end=self.row_end(i);if end<=r.end{push(i,end);i=end;}else{i+=2;}}
            else if self.units[i]==ROW_END{i+=2;}else if self.units[i]==CELL{i+=1;}
            else if self.units[i]==PARA&&i>0&&matches!(self.units[i-1],ROW|ROW_END){i+=1;}
            else{push(i,i+1);i+=1;}
        }
        // Words before a table that stays need a mark of their own.
        let mut all=vec![];for p in out{if p.start>0&&self.units[p.start-1]!=PARA&&self.units.get(p.end)==Some(&ROW)&&let Some(k)=p.clone().rev().find(|k|self.units[*k]==PARA&&!matches!(self.units[*k-1],ROW|ROW_END)){all.extend([p.start..k,k+1..p.end].into_iter().filter(|p|!p.is_empty()));}else{all.push(p);}}all
    }
    /// The nearest place where words can stand.
    pub fn snug(&self,at:usize)->usize{let at=at.min(self.len());if self.units.get(at)==Some(&ROW_END){at-1}else if at>0&&matches!(self.units[at-1],ROW|ROW_END){at+1}else{at}}
    /// The place behind a row that begins at `at`.
    pub fn row_end(&self,at:usize)->usize{(at..self.len()).find(|i|self.units[*i]==ROW_END).map_or(self.len(),|i|(i+2).min(self.len()))}
    pub fn in_table(&self,at:usize)->bool{self.units[..at.min(self.len())].iter().rfind(|u|matches!(**u,ROW|ROW_END)).is_some_and(|u|*u==ROW)}
    pub fn delete(&mut self,r:Range<usize>)->usize{let r=r.start.min(self.len())..r.end.min(self.len());let parts=self.parts(r.clone());let n=parts.iter().map(|p|p.len()).sum();for p in parts.into_iter().rev(){self.change(p,Piece::default());}n}
    pub fn insert(&mut self,at:usize,text:&[u16],style:Style)->usize{
        let at=self.snug(at);let mut units:Vec<u16>=text.iter().enumerate().filter(|(i,u)|!(**u==10&&*i>0&&text[*i-1]==13)).map(|(_,u)|match *u{10=>PARA,v if frame(v)||v==OBJECT=>32,v=>v}).collect();if units.is_empty(){return 0;}if self.units.get(at)==Some(&ROW)&&units.last()!=Some(&PARA){units.push(PARA);}let l=intern(&mut self.styles,style);
        // New marks repeat the format of the paragraph they divide.
        let mark=self.para_at(at).end;let mut f=(**self.format(mark)).clone();let id=if mark<self.len(){self.paras[mark]}else{self.tail};f.section=None;f.slide=None;let id=if (**self.format(mark)).section.is_some()||(**self.format(mark)).slide.is_some(){intern(&mut self.formats,f.clone())}else{id};f.page_break_before=false;let rest=intern(&mut self.formats,f);let mut first=true;
        let paras=units.iter().map(|u|if *u==PARA{let v=if first{id}else{rest};first=false;v}else{0}).collect();let n=units.len();let divided=!first;self.change(at..at,Piece{looks:vec![l;n],units,paras});if divided&&rest!=id{self.set_format(at+n,|p|p.page_break_before=false);}n
    }
    pub fn put(&mut self,at:usize,p:Piece)->usize{let n=p.units.len();self.change(at..at,p);n}
    /// Other letters in the same places, with their looks.
    pub fn respell(&mut self,at:usize,units:&[u16]){let mut p=self.cut(at..at+units.len());p.units.copy_from_slice(units);self.change(at..at+units.len(),p);}
    // ---- looks
    pub fn restyle(&mut self,r:Range<usize>,f:impl Fn(&mut Style)){
        let mut at=r.start;let end=r.end.min(self.len());if at>=end{return;}let mut p=self.cut(at..end);let from=at;
        while at<end{let to=self.look_end(at,end);let mut s=(*self.styles[self.looks[at] as usize]).clone();f(&mut s);let id=intern(&mut self.styles,s);p.looks[at-from..to-from].fill(id);at=to;}self.change(from..end,p);
    }
    fn set_format(&mut self,at:usize,f:impl Fn(&mut Paragraph)){let mark=self.para_at(at).end;let mut p=(**self.format(mark)).clone();f(&mut p);let id=intern(&mut self.formats,p);
        if mark<self.len(){if self.units[mark]!=ROW{let mut c=self.cut(mark..mark+1);c.paras[0]=id;self.change(mark..mark+1,c);}}else if id!=self.tail{let old=self.tail;self.tail=id;self.version+=1;self.record(Change{at:mark,old:Piece::default(),new:Piece::default(),tail:Some((old,id))});}}
    /// Every paragraph that has a part in the range.
    pub fn reformat(&mut self,r:Range<usize>,f:impl Fn(&mut Paragraph)){let mut at=self.para_at(r.start).start;loop{let p=self.para_at(at);if !(p.is_empty()&&self.units.get(p.end)==Some(&ROW))&&self.units.get(p.end)!=Some(&ROW_END){self.set_format(at,&f);}if p.end>=self.len()||p.end+1>r.end.max(r.start){if p.end+1!=r.end||r.is_empty(){break;}if p.end+1>=r.end{break;}}at=p.end+1;while at<self.len()&&at>0&&matches!(self.units[at-1],ROW|ROW_END)&&self.units[at]==PARA{at+=1;}if at>r.end||at>=r.end&&!r.is_empty(){break;}}}
    /// Where a part with its own paper ends, and that paper.
    pub fn parts_of(&self)->Vec<(usize,docx::PageSetup)>{if self.formats.iter().all(|f|f.section.is_none()){return vec![];}let mut inside=false;let mut v=vec![];for (i,u) in self.units.iter().enumerate(){match *u{ROW=>inside=true,ROW_END=>inside=false,PARA if !inside&&!(i>0&&self.units[i-1]==ROW_END)=>if let Some(p)=self.formats[self.paras[i] as usize].section{v.push((i+1,p));},_=>{}}}v}
    pub fn set_row(&mut self,mark:usize,look:RowLook){let id=intern(&mut self.rows,look);let mut c=self.cut(mark..mark+1);c.paras[0]=id;self.change(mark..mark+1,c);}
    // ---- documents
    fn write(&mut self,ps:&[Paragraph],end:u16,p:&mut Piece){for (i,q) in ps.iter().enumerate(){for r in &q.runs{let l=intern(&mut self.styles,Style{link:None,..r.style.clone()});let had=p.units.len();for u in r.text.encode_utf16(){p.units.push(match u{10=>LINE,v if v==PARA||frame(v)=>32,v=>v});}p.looks.resize(p.units.len(),l);p.paras.resize(p.units.len(),0);debug_assert!(p.units.len()>=had);}
        let mark=if i+1==ps.len(){end}else{PARA};if mark!=0{let l=q.runs.last().map(|r|Style{image:None,link:None,field:None,..r.style.clone()}).unwrap_or_default();let l=intern(&mut self.styles,l);let f=intern(&mut self.formats,Paragraph{runs:vec![],..q.clone()});p.units.push(mark);p.looks.push(l);p.paras.push(f);}}}
    /// A document as text to insert. `whole` leaves the last paragraph without its mark.
    pub fn piece(&mut self,d:&Document,whole:bool)->(Piece,Option<Paragraph>){
        let mut p=Piece::default();let n=d.paragraphs.len();
        for i in 0..=n{
            for t in d.tables.iter().filter(|t|t.at==i){for row in &t.rows{let id=intern(&mut self.rows,RowLook{cells:row.cells.iter().map(|c|(c.width,c.look)).collect(),head:row.head});p.units.extend([ROW,PARA]);p.looks.extend([0,0]);p.paras.extend([id,0]);let blank=[Paragraph::default()];for c in &row.cells{self.write(if c.paragraphs.is_empty(){&blank}else{&c.paragraphs},CELL,&mut p);}p.units.extend([ROW_END,PARA]);p.looks.extend([0,0]);p.paras.extend([0,0]);}}
            if let Some(q)=d.paragraphs.get(i){let last=i+1==n&&!d.tables.iter().any(|t|t.at==n);self.write(std::slice::from_ref(q),if last&&whole{0}else{PARA},&mut p);}
        }
        let tail=d.paragraphs.last().filter(|_|whole&&!d.tables.iter().any(|t|t.at==n)).map(|q|Paragraph{runs:vec![],..q.clone()});(p,tail)
    }
    /// Text in one look.
    pub fn one(text:&str,style:Style)->Self{let units:Vec<u16>=text.encode_utf16().collect();let n=units.len();Self{looks:vec![0;n],paras:vec![0;n],units,styles:vec![Arc::new(style)],..Self::default()}}
    pub fn load(d:&Document)->Self{let mut s=Self::default();let (p,tail)=s.piece(d,true);s.splice(0,0,&p);s.bare=tail.is_none();s.tail=intern(&mut s.formats,tail.unwrap_or_default());s}
    fn paragraph(&self,r:Range<usize>)->Paragraph{let mut p=(**self.format(r.end)).clone();p.runs.clear();let mut at=r.start;while at<r.end{let mut to=self.look_end(at,r.end);while to<r.end&&(0xdc00..0xe000).contains(&self.units[to]){to+=1;}let style=(**self.look(at)).clone();let text=String::from_utf16_lossy(&self.units[at..to]).replace('\u{b}',"\n");p.runs.push(Run{text,style});at=to;}docx::mark_urls(&mut p);p}
    pub fn document(&self)->Document{self.document_of(0..self.len())}
    /// The part of the document inside a range that does not cut a table.
    pub fn document_of(&self,r:Range<usize>)->Document{
        let mut d=Document::default();let mut i=r.start;
        while i<r.end{
            if self.units[i]==ROW{let mut t=Table{at:d.paragraphs.len(),rows:vec![]};while i<r.end&&self.units[i]==ROW{let look=self.row(i).clone();i+=2;let mut cells=vec![];let mut ps=vec![];let mut from=i;while self.units[i]!=ROW_END{if matches!(self.units[i],PARA|CELL){ps.push(self.paragraph(from..i));from=i+1;if self.units[i]==CELL{let (width,look)=look.cells.get(cells.len()).copied().unwrap_or((1440,CellLook::default()));cells.push(Cell{width,look,paragraphs:std::mem::take(&mut ps)});}}i+=1;}t.rows.push(Row{head:look.head,cells});i+=2;}d.tables.push(t);}
            else{let to=(i..r.end).find(|k|self.units[*k]==PARA||self.units[*k]==ROW).unwrap_or(r.end);d.paragraphs.push(self.paragraph(i..to));i=to+(to<r.end&&self.units[to]==PARA) as usize;}
        }
        if r.is_empty()||r.end==self.len()&&self.units[r.end-1]==PARA&&!(self.bare&&r.end>1&&self.units[r.end-2]==ROW_END){d.paragraphs.push(self.paragraph(r.end..r.end));}d
    }
    /// Every row complete and in order.
    pub fn sound(&self)->bool{let (mut i,n)=(0,self.len());while i<n{match self.units[i]{ROW=>{if i>0&&self.units[i-1]!=PARA{return false;}if self.units.get(i+1)!=Some(&PARA){return false;}let cells=self.row(i).cells.len();let mut seen=0;let mut last=PARA;i+=2;loop{match self.units.get(i){None|Some(&ROW)=>return false,Some(&ROW_END)=>break,Some(&CELL)=>{seen+=1;last=CELL;}Some(u)=>last=*u}i+=1;}if last!=CELL||seen!=cells||self.units.get(i+1)!=Some(&PARA){return false;}i+=2;}ROW_END|CELL=>return false,_=>i+=1}}self.looks.len()==n&&self.paras.len()==n}
}
#[cfg(test)]mod tests{use super::*;use crate::docx::{Align,ListKind};
struct Dice(u64);impl Dice{fn below(&mut self,n:usize)->usize{self.0=self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((self.0>>33) as usize)%n.max(1)}}
fn sample(r:&mut Dice)->Document{let words=["word ","தமிழ் ","العربية ","😀","x\ny","a\tb"];let p=|r:&mut Dice|{let mut q=Paragraph{align:[Align::Left,Align::Center,Align::Right,Align::Justify][r.below(4)],heading:r.below(3) as u8,list:[ListKind::None,ListKind::Bullet][r.below(2)],..Paragraph::default()};q.spacing.before=r.below(3) as i32*120;for i in 0..r.below(4){q.runs.push(Run{text:words[r.below(6)].repeat(1+r.below(3)),style:Style{bold:i%2==0,size:20+i as u16*2,..Style::default()}});}q};
    let mut d=Document::default();for _ in 0..1+r.below(6){d.paragraphs.push(p(r));}if r.below(2)==0{let mut t=Table::blank(r.below(d.paragraphs.len()),1+r.below(3),1+r.below(3),6000);for c in t.rows.iter_mut().flat_map(|r|&mut r.cells){c.paragraphs=(0..1+r.below(2)).map(|_|p(r)).collect();}d.tables.push(t);}d}
#[test]fn documents_come_back_the_same(){for seed in 0..400{let d=sample(&mut Dice(seed));let s=Store::load(&d);assert!(s.sound());let b=s.document();assert_eq!(b.paragraphs,d.paragraphs,"{seed}");assert_eq!(b.tables,d.tables,"{seed}");}}
#[test]fn every_edit_keeps_tables_whole_and_can_be_undone(){for seed in 0..1500{let mut r=Dice(seed);let mut s=Store::load(&sample(&mut r));let mut seen=vec![(s.document(),s.units.clone())];
    for _ in 0..12{let (a,b)=(r.below(s.len()+1),r.below(s.len()+1));let (a,b)=(a.min(b),a.max(b));s.begin((a,b),false);match r.below(5){0=>{s.delete(a..b);},1=>{s.insert(a,&"new\r text".encode_utf16().collect::<Vec<_>>(),Style::default());},2=>s.restyle(a..b,|s|s.italic=!s.italic),3=>s.reformat(a..b,|p|p.align=Align::Center),_=>{s.delete(a..(a+2).min(b));}}s.end((a,a));assert!(s.sound(),"{seed}");let now=(s.document(),s.units.clone());if seen.last()!=Some(&now){seen.push(now);}}
    let last=seen.len()-1;let mut k=last;while s.can().0{s.undo();assert!(s.sound());let now=(s.document(),s.units.clone());if k>0&&now==seen[k-1]{k-=1;}else{assert!(now==seen[k],"{seed}: undo gives an earlier state");}}assert_eq!(k,0);while s.can().1{s.redo();}assert!((s.document(),s.units.clone())==seen[last],"{seed}");}}
#[test]fn typing_is_one_step_and_marks_keep_their_format(){let mut s=Store::load(&Document::from_text("Hello"));for (i,c) in "abc".encode_utf16().enumerate(){s.begin((5+i,5+i),true);s.insert(5+i,&[c],Style::default());s.end((6+i,6+i));}assert_eq!(s.units.len(),8);assert_eq!(s.undo(),Some((5,5)));assert_eq!(s.units.len(),5);
    s.reformat(0..5,|p|{p.align=Align::Center;p.page_break_before=true;});s.insert(2,&[13],Style::default());let d=s.document();assert!(d.paragraphs.len()==2&&d.paragraphs.iter().all(|p|p.align==Align::Center)&&d.paragraphs[0].page_break_before&&!d.paragraphs[1].page_break_before);}
#[test]fn a_section_stays_with_its_mark(){
    let two=docx::PageSetup{columns:2,..Default::default()};let mut d=Document::from_text("One\nTwo\nThree");d.paragraphs[1].section=Some(two);let mut s=Store::load(&d);assert_eq!(s.parts_of(),[(8,two)]);
    // Joined with the paragraph before, the text still ends the section; divided, only its last part does.
    s.delete(3..4);assert_eq!(s.document().paragraphs.iter().map(|p|p.section).collect::<Vec<_>>(),[Some(two),None]);s.insert(2,&[PARA],Style::default());assert_eq!(s.document().paragraphs.iter().map(|p|p.section).collect::<Vec<_>>(),[None,Some(two),None]);
    // Without its mark the text belongs to what follows.
    s.delete(7..8);assert!(s.parts_of().is_empty());s.undo();assert_eq!(s.parts_of(),[(8,two)]);
}
}

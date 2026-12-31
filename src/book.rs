//! A workbook: sheets, cells, styles, and keeping all formulas up to date.
use std::{cell::RefCell,collections::{BTreeMap,HashMap,HashSet},rc::Rc,sync::Arc};
use crate::{calc::*,calc_run::{Cx,Grid,Place,Table as Known,V,World},number,objects::Object};
/// A colour: from the theme with a tint in thousandths, or fixed.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash,Default)]pub enum Ink{#[default]Auto,Rgb(u32),Theme(u8,i16)}
#[derive(Clone,Debug,PartialEq,Eq,Hash)]pub struct Font{pub name:Arc<str>,/// Twentieths of a point.
    pub size:u16,pub bold:bool,pub italic:bool,/// 1 single, 2 double.
    pub under:u8,pub strike:bool,/// 1 raised, -1 lowered.
    pub script:i8,pub ink:Ink}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash,Default)]pub struct Fill{/// 0 none, 1 solid, others are patterns; 100 shades from one colour to the other.
    pub kind:u8,pub ink:Ink,pub back:Ink}
/// Kinds: 0 none, 1 hair, 2 dotted, 3 dashed, 4 thin, 5 dash-dot, 6 dash-dot-dot, 7 double, 8 medium, 9 medium dashed, 10 medium dash-dot, 11 medium dash-dot-dot, 12 slanted, 13 thick.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash,Default)]pub struct Edge{pub kind:u8,pub ink:Ink}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash,Default)]pub struct Border{pub l:Edge,pub r:Edge,pub t:Edge,pub b:Edge,pub d:Edge,pub up:bool,pub down:bool}
#[derive(Clone,Debug,PartialEq,Eq,Hash)]pub struct Style{pub font:Font,pub fill:Fill,pub border:Border,pub num:Arc<str>,/// 0 by kind, 1 left, 2 centre, 3 right, 4 fill, 5 justify, 6 centre across, 7 spread.
    pub h:u8,/// 0 top, 1 middle, 2 bottom, 3 justify, 4 spread.
    pub v:u8,pub wrap:bool,pub shrink:bool,pub indent:u8,/// Degrees upwards, 91 to 180 downwards, 255 letters below each other.
    pub turn:u8,pub locked:bool,pub secret:bool,pub quote:bool,/// The named style this one belongs to.
    pub named:u32}
impl Default for Style{fn default()->Self{Self{font:Font{name:"Calibri".into(),size:220,bold:false,italic:false,under:0,strike:false,script:0,ink:Ink::Theme(1,0)},fill:Fill::default(),border:Border::default(),num:"General".into(),h:0,v:2,wrap:false,shrink:false,indent:0,turn:0,locked:true,secret:false,quote:false,named:0}}}
/// Formats that change only some things, for conditional formats.
#[derive(Clone,Debug,PartialEq,Default)]pub struct Touch{pub bold:Option<bool>,pub italic:Option<bool>,pub under:Option<u8>,pub strike:Option<bool>,pub ink:Option<Ink>,pub fill:Option<Fill>,pub border:Option<Border>,pub num:Option<Arc<str>>,pub raw:String}
#[derive(Clone,Debug,PartialEq)]pub struct Formula{pub node:Node,/// 0 one cell as in old files, 1 results may fill other cells, 2 an array over a fixed range.
    pub mode:u8,/// The text of something that cannot be worked out here. Its last result stays.
    pub fixed:Option<String>,pub area:(u32,u32),/// Whether ranges were worked out cell by cell.
    pub wide:bool}
#[derive(Clone,Debug,PartialEq,Default)]pub struct Cell{pub v:Value,pub style:u32,pub f:Option<Arc<Formula>>,/// The formula whose result this is.
    pub from:Option<At>,/// Text with several looks, as in the file.
    pub rich:Option<Arc<Rich>>}
#[derive(Clone,Debug,PartialEq)]pub struct Rich{pub xml:String,pub runs:Vec<(String,Option<Font>)>}
#[derive(Clone,Debug,PartialEq,Default)]pub struct Row{/// In order of their columns.
    pub cells:Vec<(u32,Cell)>,/// Points, when set by hand or by the file.
    pub height:Option<f32>,pub custom:bool,/// 1 by a filter, 2 by hand.
    pub hidden:u8,pub style:Option<u32>,pub level:u8,pub folded:bool}
impl Row{
    pub fn get(&self,c:u32)->Option<&Cell>{self.cells.binary_search_by_key(&c,|x|x.0).ok().map(|i|&self.cells[i].1)}
    pub fn cell(&mut self,c:u32,style:u32)->&mut Cell{let i=match self.cells.binary_search_by_key(&c,|x|x.0){Ok(i)=>i,Err(i)=>{self.cells.insert(i,(c,Cell{style,..Cell::default()}));i}};&mut self.cells[i].1}
    fn bare(&self)->bool{self.cells.is_empty()&&self.height.is_none()&&self.hidden==0&&self.style.is_none()&&self.level==0&&!self.folded}
}
#[derive(Clone,Debug,PartialEq)]pub struct Column{pub a:u32,pub b:u32,/// Letters, as files count them.
    pub width:Option<f64>,pub style:u32,pub hidden:bool,pub level:u8,pub folded:bool}
#[derive(Clone,Debug,PartialEq)]pub enum Test{Cell(u8,Vec<Node>),Formula(Node),/// 0 contains, 1 does not contain, 2 begins, 3 ends.
    Text(u8,String),Blank(bool),Error(bool),Twice(bool),Top{n:u32,percent:bool,low:bool},Mean{above:bool,equal:bool,dev:u8},When(String),Scale(Vec<(Stop,Ink)>),Bar{lo:Stop,hi:Stop,ink:Ink,solid:bool,only:bool},Icons{set:String,at:Vec<(Stop,bool)>,back:bool,only:bool},Raw}
/// Where a colour or bar begins: min, max, num, percent, percentile, formula, autoMin or autoMax.
#[derive(Clone,Debug,PartialEq)]pub struct Stop{pub kind:String,pub node:Option<Node>}
#[derive(Clone,Debug,PartialEq)]pub struct Rule{pub areas:Vec<Rect>,pub test:Test,pub look:Option<Touch>,pub order:i32,pub last:bool,/// As in the file, for what is not understood.
    pub raw:String,/// Written in the newer part of the file.
    pub new:bool}
#[derive(Clone,Debug,PartialEq)]pub struct Valid{pub areas:Vec<Rect>,/// 0 any, 1 whole number, 2 number, 3 list, 4 date, 5 time, 6 length, 7 formula.
    pub kind:u8,/// 0 between, 1 not between, 2 equal, 3 not equal, 4 more, 5 less, 6 at least, 7 at most.
    pub op:u8,pub a:Option<Node>,pub b:Option<Node>,pub blank:bool,pub arrow:bool,/// 0 refuse, 1 warn, 2 tell.
    pub how:u8,pub error:Option<(String,String)>,pub hint:Option<(String,String)>,pub new:bool}
#[derive(Clone,Debug,PartialEq)]pub struct Link{pub area:Rect,pub target:String,pub place:String,pub tip:String}
#[derive(Clone,Debug,PartialEq)]pub struct Note{pub author:String,pub text:String}
#[derive(Clone,Debug,PartialEq)]pub struct Table{pub id:u32,pub name:String,pub rect:Rect,pub cols:Vec<String>,pub head:bool,pub total:bool,pub filter:bool,pub look:String,/// 1 stripes, 2 column stripes, 4 first column, 8 last column.
    pub flags:u8,pub part:String,pub criteria:Vec<(u32,Pass)>}
#[derive(Clone,Debug,PartialEq)]pub enum Pass{/// Texts as shown, and whether empty cells pass.
    Values(Vec<String>,bool),/// Two conditions like ">5"; both must hold, or one.
    Tests(Vec<String>,bool),Top{n:f64,percent:bool,low:bool},Mean(bool),Raw(String)}
#[derive(Clone,Debug,PartialEq,Default)]pub struct Filter{pub rect:Option<Rect>,pub cols:Vec<(u32,Pass)>}
/// Something that lies over the cells.
#[derive(Clone,Debug,PartialEq)]pub struct Item{pub at:At,/// Distance from the corner of that cell, in points.
    pub dx:f32,pub dy:f32,pub object:Arc<Object>,/// Ranges of a chart: name, labels and values of each series.
    pub data:Vec<[Option<Node>;3]>,/// Moves with cells: 0 and grows, 1 moves only, 2 stays.
    pub hold:u8,/// What it was when it was read.
    pub raw:Option<Arc<Read>>,pub id:u32}
#[derive(Clone,Debug,PartialEq)]pub struct Read{pub xml:String,pub object:Arc<Object>,pub data:Vec<[Option<Node>;3]>,pub at:At,pub dx:f32,pub dy:f32,pub chart:String}
#[derive(Clone,Debug,PartialEq)]pub struct Page{pub landscape:bool,pub paper:u32,pub scale:u32,/// Pages wide and high; 0 as many as needed.
    pub fit:Option<(u32,u32)>,/// Inches: left, right, top, bottom, header, footer.
    pub margins:[f64;6],pub header:String,pub footer:String,pub grid:bool,pub heads:bool,pub middle:(bool,bool),pub down_first:bool,pub rows:Vec<u32>,pub cols:Vec<u32>}
impl Default for Page{fn default()->Self{Self{landscape:false,paper:9,scale:100,fit:None,margins:[0.7,0.7,0.75,0.75,0.3,0.3],header:String::new(),footer:String::new(),grid:false,heads:false,middle:(false,false),down_first:true,rows:vec![],cols:vec![]}}}
#[derive(Clone,Debug,PartialEq)]pub struct Sheet{pub id:u32,pub name:String,/// 0 shown, 1 hidden, 2 hidden so that only programs show it.
    pub state:u8,/// Empty for sheets of cells; the kind of others, which are kept as they are.
    pub other:String,pub part:String,pub rows:BTreeMap<u32,Arc<Row>>,pub cols:Vec<Column>,pub wide:f64,pub high:f32,pub merges:Vec<Rect>,/// Rows and columns that stay in place.
    pub hold:(u32,u32),pub top:At,pub zoom:u32,pub grid:bool,pub heads:bool,pub right:bool,pub zeros:bool,pub tab:Ink,pub cursor:At,pub picked:Vec<Rect>,pub rules:Vec<Rule>,pub valid:Vec<Valid>,pub links:Vec<Link>,pub notes:BTreeMap<At,Note>,pub tables:Vec<Table>,pub pivots:Vec<crate::pivot::Pivot>,pub filter:Filter,pub items:Vec<Item>,pub page:Page,/// Protected, with what is allowed as in the file.
    pub guard:Option<String>,/// Newer parts of the file that hold references, kept as text.
    pub extra:Vec<(String,String)>}
impl Sheet{
    pub fn new(id:u32,name:&str)->Self{Self{id,name:name.into(),state:0,other:String::new(),part:String::new(),rows:BTreeMap::new(),cols:vec![],wide:9.140625,high:15.0,merges:vec![],hold:(0,0),top:(0,0),zoom:100,grid:true,heads:true,right:false,zeros:true,tab:Ink::Auto,cursor:(0,0),picked:vec![Rect::one((0,0))],rules:vec![],valid:vec![],links:vec![],notes:BTreeMap::new(),tables:vec![],pivots:vec![],filter:Filter::default(),items:vec![],page:Page::default(),guard:None,extra:vec![]}}
    pub fn cell(&self,a:At)->Option<&Cell>{self.rows.get(&a.0)?.get(a.1)}
    pub fn value(&self,a:At)->Value{self.cell(a).map_or(Value::Empty,|c|c.v.clone())}
    pub fn column(&self,c:u32)->Option<&Column>{self.cols.iter().find(|k|k.a<=c&&c<=k.b)}
    pub fn style_at(&self,a:At)->u32{let r=self.rows.get(&a.0);r.and_then(|r|r.get(a.1)).map(|c|c.style).or(r.and_then(|r|r.style)).or(self.column(a.1).map(|c|c.style)).unwrap_or(0)}
    pub fn row_mut(&mut self,r:u32)->&mut Row{Arc::make_mut(self.rows.entry(r).or_default())}
    pub fn cell_mut(&mut self,a:At)->&mut Cell{let s=self.style_at(a);self.row_mut(a.0).cell(a.1,s)}
    /// The part of the sheet with something in it; only its first cell when it is empty.
    pub fn used(&self)->Rect{let mut o:Option<Rect>=None;for (r,row) in &self.rows{let mut i=row.cells.iter().filter(|c|!c.1.v.is_empty()||c.1.f.is_some());if let Some(a)=i.next(){let b=i.next_back().unwrap_or(a);let q=Rect{r0:*r,r1:*r,c0:a.0,c1:b.0};o=Some(o.map_or(q,|p|p.join(&q)));}}o.unwrap_or(Rect::one((0,0)))}
    /// The same, with cells that only look like something.
    pub fn drawn(&self)->Rect{let mut o=self.used();for (r,row) in &self.rows{if let (Some(a),Some(b))=(row.cells.first(),row.cells.last()){o=o.join(&Rect{r0:*r,r1:*r,c0:a.0,c1:b.0});}}for m in &self.merges{o=o.join(m);}o}
    pub fn merged(&self,a:At)->Option<Rect>{self.merges.iter().find(|m|m.has(a)).copied()}
    pub fn is_cells(&self)->bool{self.other.is_empty()}
    /// Pixels at 96 per inch.
    pub fn col_px(&self,c:u32)->f32{let k=self.column(c);if k.is_some_and(|k|k.hidden){return 0.0;}width_px(k.and_then(|k|k.width).unwrap_or(self.wide))}
    pub fn row_px(&self,r:u32)->f32{match self.rows.get(&r){Some(w) if w.hidden>0=>0.0,Some(w)=>(w.height.unwrap_or(self.high)*4.0/3.0).round(),None=>(self.high*4.0/3.0).round()}}
    pub fn change_column(&mut self,a:u32,b:u32,f:&dyn Fn(&mut Column)){
        let mut o=vec![];let mut at=a;for k in self.cols.drain(..){if k.b<a||k.a>b{o.push(k);continue;}if k.a<a{o.push(Column{b:a-1,..k.clone()});}let (x,y)=(k.a.max(a),k.b.min(b));if x>at{let mut n=Column{a:at,b:x-1,width:None,style:0,hidden:false,level:0,folded:false};f(&mut n);o.push(n);}let mut n=Column{a:x,b:y,..k.clone()};f(&mut n);o.push(n);at=y+1;if k.b>b{o.push(Column{a:b+1,..k});}}
        if at<=b{let mut n=Column{a:at,b,width:None,style:0,hidden:false,level:0,folded:false};f(&mut n);o.push(n);}o.sort_by_key(|k|k.a);let mut m:Vec<Column>=vec![];for k in o{if k.width.is_none()&&k.style==0&&!k.hidden&&k.level==0&&!k.folded{continue;}if let Some(l)=m.last_mut()&&l.b+1==k.a&&l.width==k.width&&l.style==k.style&&l.hidden==k.hidden&&l.level==k.level&&l.folded==k.folded{l.b=k.b;}else{m.push(k);}}self.cols=m;
    }
    pub fn table_at(&self,a:At)->Option<&Table>{self.tables.iter().find(|t|t.rect.has(a))}
    pub fn sweep(&mut self){self.rows.retain(|_,r|!r.bare());}
}
pub fn width_px(w:f64)->f32{((256.0*w+18.0)/256.0*7.0).trunc() as f32}
pub fn px_width(p:f32)->f64{(p as f64/7.0*256.0).round()/256.0}
#[derive(Clone,Debug,PartialEq)]pub struct Name{pub name:String,pub sheet:Option<u32>,pub node:Node,pub hidden:bool,pub note:String}
#[derive(Clone,Debug)]pub struct Named{pub name:String,pub xf:u32,pub style:Style}
#[derive(Clone)]pub struct Snap{pub sheets:Vec<Arc<Sheet>>,pub names:Arc<Vec<Name>>,pub active:usize,pub label:String}
pub struct Book{
    pub sheets:Vec<Arc<Sheet>>,pub names:Arc<Vec<Name>>,pub active:usize,pub styles:Vec<Arc<Style>>,known:HashMap<Arc<Style>,u32>,/// How many styles the file had.
    pub kept_styles:usize,pub theme:[u32;12],pub fonts:[String;2],pub named:Vec<Named>,pub pack:crate::package::Pack,/// The sheets as they were read, to see what changed.
    pub first:Vec<Arc<Sheet>>,pub first_names:Arc<Vec<Name>>,pub undo:Vec<Snap>,pub redo:Vec<Snap>,index:Option<Rc<Index>>,touched:Vec<(u32,Rect)>,all:bool,pub next:u32,pub old_dates:bool,/// Work out formulas only when asked.
    pub by_hand:bool,pub locked:bool,/// Formulas worked out last time.
    pub worked:usize,pub loops:Vec<(u32,At)>}
#[derive(Default)]struct Index{f:Vec<(u32,At)>,by:HashMap<(u32,At),u32>,points:HashMap<(u32,At),Vec<u32>>,ranges:Vec<(u32,Rect,Vec<u32>)>,near:HashMap<(u32,u32),Vec<u32>>,tall:HashMap<u32,Vec<u32>>,volatile:Vec<u32>,filtered:Vec<u32>,arrays:Vec<u32>}
impl Names for Book{fn sheet_id(&self,n:&str)->Option<u32>{self.sheets.iter().find(|s|s.name.eq_ignore_ascii_case(n)||s.name.to_lowercase()==n.to_lowercase()).map(|s|s.id)}fn sheet_name(&self,i:u32)->Option<String>{self.sheet(i).map(|s|s.name.clone())}}
impl Default for Book{fn default()->Self{Self::new()}}
impl Book{
    pub fn new()->Self{let d=Arc::new(Style::default());let mut b=Self{sheets:vec![Arc::new(Sheet::new(1,"Sheet1"))],names:Arc::default(),active:0,styles:vec![d.clone()],known:HashMap::new(),kept_styles:0,theme:[0,0xffffff,0x0e2841,0xe8e8e8,0x156082,0xe97132,0x196b24,0x0f9ed5,0xa02b93,0x4ea72e,0x467886,0x96607d],fonts:["Calibri Light".into(),"Calibri".into()],named:vec![],pack:crate::package::Pack::new(),first:vec![],first_names:Arc::default(),undo:vec![],redo:vec![],index:None,touched:vec![],all:false,next:2,old_dates:false,by_hand:false,locked:false,worked:0,loops:vec![]};b.known.insert(d,0);b}
    pub fn sheet(&self,id:u32)->Option<&Arc<Sheet>>{self.sheets.iter().find(|s|s.id==id)}
    pub fn sheet_mut(&mut self,id:u32)->Option<&mut Sheet>{self.sheets.iter_mut().find(|s|s.id==id).map(Arc::make_mut)}
    pub fn now(&self)->&Arc<Sheet>{&self.sheets[self.active.min(self.sheets.len()-1)]}
    pub fn now_mut(&mut self)->&mut Sheet{let i=self.active.min(self.sheets.len()-1);Arc::make_mut(&mut self.sheets[i])}
    pub fn style(&self,i:u32)->&Arc<Style>{self.styles.get(i as usize).unwrap_or(&self.styles[0])}
    pub fn intern(&mut self,s:Style)->u32{if let Some(i)=self.known.get(&s){return *i;}let i=self.styles.len() as u32;let s=Arc::new(s);self.styles.push(s.clone());self.known.insert(s,i);i}
    pub fn set_styles(&mut self,v:Vec<Style>){self.known.clear();self.styles=v.into_iter().map(Arc::new).collect();if self.styles.is_empty(){self.styles.push(Arc::default());}for (i,s) in self.styles.iter().enumerate().rev(){self.known.insert(s.clone(),i as u32);}self.kept_styles=self.styles.len();}
    pub fn color(&self,i:Ink,auto:u32)->u32{match i{Ink::Auto=>auto,Ink::Rgb(c)=>c,Ink::Theme(k,t)=>tint(self.theme[match k{0=>1,1=>0,2=>3,3=>2,k=>k as usize}.min(11)],t as f64/1000.0)}}

    // Steps back and forward.
    pub fn snap(&self,label:&str)->Snap{Snap{sheets:self.sheets.clone(),names:self.names.clone(),active:self.active,label:label.into()}}
    /// Remember how things are before a change.
    pub fn step(&mut self,label:&str){let s=self.snap(label);self.undo.push(s);if self.undo.len()>200{self.undo.remove(0);}self.redo.clear();}
    pub fn back(&mut self,forward:bool)->Option<String>{let (from,to)=if forward{(&mut self.redo,&mut self.undo)}else{(&mut self.undo,&mut self.redo)};let s=from.pop()?;to.push(Snap{sheets:std::mem::replace(&mut self.sheets,s.sheets),names:std::mem::replace(&mut self.names,s.names),active:self.active,label:s.label.clone()});self.active=s.active;self.index=None;self.touched.clear();Some(s.label)}
    /// Forget a step that changed nothing.
    pub fn unstep(&mut self){if let Some(s)=self.undo.pop(){self.sheets=s.sheets;self.names=s.names;self.active=s.active;self.index=None;self.touched.clear();}}
    pub fn mark(&mut self,sheet:u32,r:Rect){self.touched.push((sheet,r));}
    /// Something about formulas, names or tables changed.
    pub fn restructure(&mut self,all:bool){self.index=None;self.all|=all;}

    /// Put what somebody typed into a cell.
    pub fn enter(&mut self,sheet:u32,a:At,t:&str)->Result<(),String>{
        let mut style=(**self.style(self.sheet(sheet).map_or(0,|s|s.style_at(a)))).clone();let mut cell=Cell::default();
        if let Some(b)=self.sheet(sheet).and_then(|s|s.cell(a)).and_then(|c|c.from){return Err(format!("This cell shows a result of the formula in {}. Change that formula instead.",cell_name(b)));}
        if let Some(r)=self.fixed_array(sheet,a)&&!r.single(){return Err(format!("{} belongs to one array formula and changes only as a whole.",r.name()));}
        let text=t.trim();let sign=text.starts_with(['+','-'])&&text.len()>1&&number::typed(text).is_none()&&text[1..].starts_with(|c:char|c.is_ascii_alphanumeric()||matches!(c,'('|'$'|'.'));
        if style.num.as_ref()=="@"&&!text.starts_with('='){cell.v=if t.is_empty(){Value::Empty}else{Value::text(t)};}
        else if (text.starts_with('=')&&text.len()>1)||sign{let src=if sign{text}else{&text[1..]};let node=match parse(src,self){Ok(n)=>n,Err(e) if !sign=>return Err(e),Err(_)=>{cell.v=Value::text(t);self.place(sheet,a,cell,style);return Ok(());}};
            if style.num.as_ref()=="General"&&let Some(n)=self.format_of(&node,sheet){style.num=n;}else if style.num.as_ref()=="@"{style.num="General".into();}cell.f=Some(Arc::new(Formula{node,mode:1,fixed:None,area:(1,1),wide:false}));}
        else if let Some(q)=t.strip_prefix('\''){cell.v=Value::text(q);style.quote=true;}
        else if text.is_empty(){}
        else if text.eq_ignore_ascii_case("true")||text.eq_ignore_ascii_case("false"){cell.v=Value::Bool(text.eq_ignore_ascii_case("true"));}
        else if let Some(e)=Fault::read(text){cell.v=Value::Err(e);}
        else if let Some((v,n))=number::typed(text){let now=number::code(&style.num);let v=if now.percent()&&n=="General"{v/100.0}else{v};cell.v=Value::Num(v);if style.num.as_ref()=="General"&&n!="General"{style.num=n.into();}}
        else{cell.v=Value::text(t);if t.contains('\n'){style.wrap=true;}}
        self.place(sheet,a,cell,style);Ok(())
    }
    /// One formula whose results fill a fixed range.
    pub fn enter_array(&mut self,sheet:u32,r:Rect,t:&str)->Result<(),String>{
        let Some(f)=t.trim().strip_prefix('=').filter(|f|!f.is_empty()) else{return Err("An array formula begins with an equal sign.".into())};if r.count()>100_000{return Err("An array formula can fill up to 100,000 cells.".into());}let node=parse(f,self)?;
        let s=self.sheet(sheet).ok_or("This sheet is gone.")?;if s.merges.iter().any(|m|m.meet(&r).is_some()){return Err("Array formulas cannot be used in joined cells.".into());}if s.tables.iter().any(|t|t.rect.meet(&r).is_some()){return Err("Array formulas cannot be used in a table.".into());}
        for a in r.cells(){if let Some(q)=self.fixed_array(sheet,a)&&!q.inside(&r){return Err(format!("{} belongs to one array formula and changes only as a whole.",q.name()));}}
        for a in r.cells(){let style=self.sheet(sheet).map_or(0,|s|s.style_at(a));self.set(sheet,a,Cell{style,..Cell::default()});}
        let style=self.sheet(sheet).map_or(0,|s|s.style_at(r.start()));self.set(sheet,r.start(),Cell{style,f:Some(Arc::new(Formula{node,mode:2,fixed:None,area:(r.rows(),r.cols()),wide:false})),..Cell::default()});Ok(())
    }
    fn place(&mut self,sheet:u32,a:At,mut c:Cell,style:Style){if c.f.is_none(){let mut s=style;if !matches!(c.v,Value::Text(_)){s.quote=false;}c.style=self.intern(s);}else{c.style=self.intern(style);}self.set(sheet,a,c);}
    /// The number format a formula gets from what it uses.
    fn format_of(&self,n:&Node,own:u32)->Option<Arc<str>>{match n{Node::Paren(n)|Node::Neg(n)|Node::Plus(n)=>self.format_of(n,own),Node::Ref(r) if r.whole==0=>{let s=self.sheet(r.sheet.unwrap_or(own))?;let f=self.style(s.style_at((r.a.row,r.a.col))).num.clone();(&*f!="General"&&&*f!="@").then_some(f)},Node::Bin(Op::Add|Op::Sub,a,b)=>{let (x,y)=(self.format_of(a,own),self.format_of(b,own));if let (Some(x),Some(y))=(&x,&y)&&number::code(x).is_date()&&number::code(y).is_date(){return None;}x.or(y)},Node::Bin(Op::Mul|Op::Div,a,b)=>{let x=self.format_of(a,own).filter(|f|!number::code(f).is_date()&&!f.contains('%'));x.or_else(||if matches!(n,Node::Bin(Op::Mul,..)){self.format_of(b,own).filter(|f|!number::code(f).is_date()&&!f.contains('%'))}else{None})},
        Node::Call(f,a)=>match f.name{"TODAY"|"DATE"|"EDATE"|"EOMONTH"|"WORKDAY"|"WORKDAY.INTL"|"DATEVALUE"=>Some("m/d/yyyy".into()),"NOW"=>Some("m/d/yyyy h:mm".into()),"TIME"|"TIMEVALUE"=>Some("h:mm AM/PM".into()),"PMT"|"PV"|"FV"|"IPMT"|"PPMT"|"NPV"|"DB"|"DDB"|"SLN"|"SYD"=>Some("#,##0.00".into()),"IRR"|"RATE"|"XIRR"|"MIRR"=>Some("0.00%".into()),"SUM"|"AVERAGE"|"MAX"|"MIN"|"MEDIAN"|"ROUND"|"ABS"|"SUMIF"|"SUBTOTAL"=>a.iter().find_map(|a|self.format_of(a,own)),_=>None},_=>None}}
    /// The range of an array formula of the old kind around a cell.
    pub fn fixed_array(&self,sheet:u32,a:At)->Option<Rect>{let s=self.sheet(sheet)?;let c=s.cell(a)?;let at=c.from.unwrap_or(a);let f=s.cell(at)?.f.as_ref()?;(f.mode==2).then(||Rect{r0:at.0,c0:at.1,r1:at.0+f.area.0-1,c1:at.1+f.area.1-1})}
    pub fn spill_of(&self,sheet:u32,a:At)->Option<(At,Rect)>{let s=self.sheet(sheet)?;let c=s.cell(a)?;let at=c.from.unwrap_or(a);let f=s.cell(at)?.f.as_ref()?;(f.area!=(1,1)).then(||(at,Rect{r0:at.0,c0:at.1,r1:at.0+f.area.0-1,c1:at.1+f.area.1-1}))}
    /// Replace a cell. Results that lay in other cells go away with their formula.
    pub fn set(&mut self,sheet:u32,a:At,mut c:Cell){
        let Some(s)=self.sheet_mut(sheet) else{return};let old=s.cell(a).cloned();if old.as_ref()==Some(&c){return;}let had=old.as_ref().is_some_and(|o|o.f.is_some());let area=old.as_ref().and_then(|o|o.f.as_ref()).map_or((1,1),|f|f.area);
        if area!=(1,1){let r=Rect{r0:a.0,c0:a.1,r1:a.0+area.0-1,c1:a.1+area.1-1};for p in r.cells(){if p!=a&&s.cell(p).is_some_and(|c|c.from==Some(a)){let c=s.cell_mut(p);c.v=Value::Empty;c.from=None;}}self.touched.push((sheet,r));}
        if let Some(f)=&mut c.f&&f.area!=(1,1)&&f.mode!=2{Arc::make_mut(f).area=(1,1);}
        let has=c.f.is_some();let s=self.sheet_mut(sheet).unwrap();if c==Cell::default()&&s.style_at(a)==0{if let Some(r)=s.rows.get_mut(&a.0){let r=Arc::make_mut(r);if let Ok(i)=r.cells.binary_search_by_key(&a.1,|x|x.0){r.cells.remove(i);}}}else{let st=c.style;*s.row_mut(a.0).cell(a.1,st)=c;}
        if had||has{self.index=None;}self.touched.push((sheet,Rect::one(a)));
    }
    pub fn input_text(&self,sheet:u32,a:At)->String{let Some(c)=self.sheet(sheet).and_then(|s|s.cell(a)) else{return String::new()};if let Some(f)=&c.f{return format!("={}",f.fixed.clone().unwrap_or_else(||text(&f.node,self,false)));}
        match &c.v{Value::Num(v)=>{let k=number::code(&self.style(c.style).num);if k.is_date()&&*v>=0.0{let whole=v.fract()==0.0;if *v<1.0&&!whole{number::code("h:mm:ss AM/PM").number(*v,20).text}else if whole{number::code("m/d/yyyy").number(*v,20).text}else{number::code("m/d/yyyy h:mm:ss").number(*v,20).text}}else if k.percent(){format!("{}%",number::plain(v*100.0))}else{number::plain(*v)}},Value::Text(t)=>{let s=self.style(c.style);if &*s.num!="@"&&(s.quote||t.starts_with('=')||number::typed(t).is_some()){format!("'{t}")}else{t.to_string()}},v=>v.plain()}}
    /// How a cell shows its value.
    pub fn shown(&self,sheet:&Sheet,a:At,wide:usize)->number::Shown{let Some(c)=sheet.cell(a) else{return number::Shown::default()};let k=number::code(&self.style(c.style).num);match &c.v{Value::Num(v)=>if *v==0.0&&!sheet.zeros{number::Shown::default()}else{k.number(*v,wide)},Value::Text(t)=>k.text(t),v=>number::Shown{text:v.plain(),..Default::default()}}}

    // Formulas.
    fn index(&mut self)->Rc<Index>{
        if let Some(i)=&self.index{return i.clone();}let mut x=Index::default();let mut same:HashMap<(u32,Rect),u32>=HashMap::new();
        for s in &self.sheets{for (r,row) in &s.rows{for (c,cell) in &row.cells{let Some(f)=&cell.f else{continue};let id=x.f.len() as u32;let at=(*r,*c);x.f.push((s.id,at));x.by.insert((s.id,at),id);if f.fixed.is_some(){continue;}if f.mode==1&&(f.wide||f.area!=(1,1)){x.arrays.push(id);}
            let mut uses=vec![];let mut flags=0u8;self.uses(&f.node,s.id,at,&mut uses,&mut flags,0);if flags&1>0{x.volatile.push(id);}if flags&2>0{x.filtered.push(id);}
            for (s,q) in uses{if q.count()<=2{for a in q.cells(){let l=x.points.entry((s,a)).or_default();if l.last()!=Some(&id){l.push(id);}}}else{let n=*same.entry((s,q)).or_insert_with(||{x.ranges.push((s,q,vec![]));let n=x.ranges.len() as u32-1;if q.r1/128-q.r0/128<=8{for b in q.r0/128..=q.r1/128{x.near.entry((s,b)).or_default().push(n);}}else{x.tall.entry(s).or_default().push(n);}n});let l=&mut x.ranges[n as usize].2;if l.last()!=Some(&id){l.push(id);}}}
        }}}
        let r=Rc::new(x);self.index=Some(r.clone());r
    }
    /// Every range a formula reads, as far as its text tells.
    fn uses(&self,n:&Node,own:u32,at:At,o:&mut Vec<(u32,Rect)>,flags:&mut u8,deep:u32){visit(n,&mut|n|match n{
        Node::Ref(r)=>{let s=r.sheet.unwrap_or(own);if let Some(to)=r.to{let p=|i|self.sheets.iter().position(|s|s.id==i);if let (Some(a),Some(b))=(p(s),p(to)){for s in &self.sheets[a.min(b)..=a.max(b)]{o.push((s.id,r.rect()));}}}else{o.push((s,r.rect()));}},
        Node::Field(f)=>{let t=if f.table.is_empty(){self.sheet(own).and_then(|s|s.table_at(at)).map(|t|(own,t.rect))}else{self.find_table(&f.table).map(|(s,t)|(s,t.rect))};o.extend(t);},
        Node::Name(s,n) if deep<20=>if let Some(n)=self.name(*s,own,n){self.uses(&n,own,at,o,flags,deep+1);},
        Node::Call(f,_)=>match f.name{"RAND"|"RANDBETWEEN"|"RANDARRAY"|"NOW"|"TODAY"|"OFFSET"|"INDIRECT"|"CELL"|"INFO"=>*flags|=1,"SUBTOTAL"|"AGGREGATE"=>*flags|=2,_=>{}},_=>{}});}
    pub fn find_table(&self,name:&str)->Option<(u32,&Table)>{self.sheets.iter().find_map(|s|s.tables.iter().find(|t|t.name.eq_ignore_ascii_case(name)).map(|t|(s.id,t)))}
    pub fn name(&self,scope:Option<u32>,own:u32,name:&str)->Option<Node>{let at=scope.unwrap_or(own);let f=|s:Option<u32>|self.names.iter().find(|n|n.sheet==s&&n.name.eq_ignore_ascii_case(name)).map(|n|n.node.clone());f(Some(at)).or_else(||f(None))}
    /// Cells a formula reads directly, and formulas that read a cell.
    pub fn sources(&self,sheet:u32,a:At)->Vec<(u32,Rect)>{let mut o=vec![];if let Some(f)=self.sheet(sheet).and_then(|s|s.cell(a)).and_then(|c|c.f.as_ref()){self.uses(&f.node,sheet,a,&mut o,&mut 0,0);}o}
    pub fn readers(&mut self,sheet:u32,a:At)->Vec<(u32,At)>{let x=self.index();let mut o:Vec<u32>=x.points.get(&(sheet,a)).cloned().unwrap_or_default();for n in x.near.get(&(sheet,a.0/128)).into_iter().chain(x.tall.get(&sheet)).flatten(){let q=&x.ranges[*n as usize];if q.1.has(a){o.extend(&q.2);}}o.sort();o.dedup();o.into_iter().map(|i|x.f[i as usize]).collect()}
    /// Work out every formula whose sources changed.
    pub fn recalc(&mut self,volatile:bool){if !self.by_hand||self.all{self.work(volatile,false);}}
    pub fn recalc_all(&mut self){self.all=true;self.work(true,false);}
    pub fn filters_changed(&mut self){if !self.by_hand{self.work(false,true);}}
    fn work(&mut self,volatile:bool,filtered:bool){
        let x=self.index();let n=x.f.len();let touched=std::mem::take(&mut self.touched);self.worked=0;self.loops.clear();if n==0{self.all=false;return;}
        let mut run=Run{x:&x,state:vec![0;n],fired:vec![false;x.ranges.len()],list:vec![],open:vec![]};
        if self.all{for i in 0..n{run.dirty(i as u32,self);}}else{
            for (s,r) in &touched{
                // A changed formula itself, results that may now have room, and everything that reads these cells.
                if r.count()<=64{for a in r.cells(){if let Some(i)=x.by.get(&(*s,a)){run.dirty(*i,self);}run.cell(*s,a,self);}}else{for (i,f) in x.f.iter().enumerate(){if f.0==*s&&r.has(f.1){run.dirty(i as u32,self);}}for (p,l) in &x.points{if p.0==*s&&r.has(p.1){for i in l{run.dirty(*i,self);}}}for (k,q) in x.ranges.iter().enumerate(){if q.0==*s&&q.1.meet(r).is_some(){run.fire(k,self);}}}
                for i in &x.arrays{let f=x.f[*i as usize];if f.0==*s&&r.r1>=f.1.0&&r.c1>=f.1.1{let area=self.sheet(f.0).and_then(|s|s.cell(f.1)).and_then(|c|c.f.as_ref().map(|f|(f.area,matches!(c.v,Value::Err(Fault::Spill)))));if area.is_some_and(|(a,bad)|bad||Rect{r0:f.1.0,c0:f.1.1,r1:f.1.0+a.0-1,c1:f.1.1+a.1-1}.meet(r).is_some()){run.dirty(*i,self);}}}
            }
            if volatile||!touched.is_empty(){for i in &x.volatile{run.dirty(*i,self);}}if filtered{for i in &x.filtered{run.dirty(*i,self);}}
        }
        self.all=false;run.flow(self);let mut list=std::mem::take(&mut run.list);list.sort_unstable();let mut tries:HashMap<u32,u32>=HashMap::new();let cache=Cache::default();let mut k=0;
        while k<list.len(){
            let mut stack=vec![list[k]];k+=1;
            while let Some(&i)=stack.last(){
                if run.state[i as usize]==0{stack.pop();continue;}let (sheet,at)=x.f[i as usize];let Some(f)=self.sheet(sheet).and_then(|s|s.cell(at)).and_then(|c|c.f.clone()) else{run.state[i as usize]=0;stack.pop();continue;};
                if f.fixed.is_some(){run.state[i as usize]=0;stack.pop();continue;}
                let (mut v,need,wide)={let w=Eye{b:self,x:&x,state:&run.state,need:RefCell::new(vec![]),cache:&cache};let cx=Cx::new(&w,sheet,at,f.mode>0);let v=cx.eval(&f.node);let v=match v{V::Area(ref p) if f.mode==0||p.len()!=1=>V::One(if f.mode==0{cx.cut(&v)}else{cx.first(&v)}),V::Area(_)=>V::Grid(cx.grid(&v)),V::Fun(_)=>V::One(Value::Err(Fault::Calc)),V::Grid(ref g) if f.mode==0=>V::One(g.v.first().cloned().unwrap_or_default()),v=>v};let m=cx.mattered.get();drop(cx);(v,w.need.into_inner(),m)};
                if !need.is_empty(){let round=need.iter().any(|j|run.state[*j as usize]==2||*j==i);if round{self.loops.push((sheet,at));v=V::One(Value::Err(Fault::Loop));}else{run.state[i as usize]=2;stack.extend(need);continue;}}
                run.state[i as usize]=0;stack.pop();self.worked+=1;let changed=self.store(sheet,at,&f,v,wide,&cache);
                if !changed.is_empty(){run.fired.fill(false);for a in changed{run.cell(sheet,a,self);}run.flow(self);for j in std::mem::take(&mut run.list){let t=tries.entry(j).or_default();*t+=1;if *t>8{run.state[j as usize]=0;}else{list.push(j);}}}
            }
        }
    }
    /// Keep a result. Cells beyond the formula itself that changed are given back.
    fn store(&mut self,sheet:u32,at:At,f:&Arc<Formula>,v:V,wide:bool,cache:&Cache)->Vec<At>{
        let grid=match &v{V::Grid(g)=>Some(g.clone()),_=>None};let clean=|v:Value|if v.is_empty(){Value::Num(0.0)}else{v};let mut one=match v{V::One(v)=>clean(v),V::Grid(g)=>clean(g.v.first().cloned().unwrap_or_default()),_=>Value::Err(Fault::Calc)};
        let mut size=if f.mode==2{f.area}else{grid.as_ref().filter(|_|f.mode==1).map_or((1,1),|g|(g.rows as u32,g.cols as u32))};let Some(s)=self.sheet_mut(sheet) else{return vec![]};let mut out=vec![];
        if f.mode==1&&size!=(1,1){let fits=(at.0+size.0<=ROWS)&&(at.1+size.1<=COLS);let r=Rect{r0:at.0,c0:at.1,r1:(at.0+size.0-1).min(ROWS-1),c1:(at.1+size.1-1).min(COLS-1)};let taken=!fits||s.rows.range(r.r0..=r.r1).any(|(y,row)|row.cells.iter().any(|(x,c)|r.has((*y,*x))&&(*y,*x)!=at&&(c.f.is_some()||c.from.is_some_and(|q|q!=at)||c.from.is_none()&&!c.v.is_empty())))||s.merges.iter().any(|m|m.meet(&r).is_some()&&!m.has(at));if taken{one=Value::Err(Fault::Spill);size=(1,1);}}
        if f.area!=(1,1)||size!=(1,1){
            let old=Rect{r0:at.0,c0:at.1,r1:at.0+f.area.0-1,c1:at.1+f.area.1-1};let new=Rect{r0:at.0,c0:at.1,r1:at.0+size.0-1,c1:at.1+size.1-1};
            if f.mode!=2{for a in old.cells(){if a!=at&&!new.has(a)&&s.cell(a).is_some_and(|c|c.from==Some(at)){let c=s.cell_mut(a);c.v=Value::Empty;c.from=None;out.push(a);}}}
            for a in new.cells(){if a==at{continue;}let (r,c)=((a.0-at.0) as usize,(a.1-at.1) as usize);let v=match &grid{Some(g)=>clean(g.wide(r,c)),None=>one.clone()};let have=s.cell(a);if have.is_none_or(|h|h.v!=v||h.from!=Some(at)){let q=s.cell_mut(a);q.v=v;q.from=Some(at);q.f=None;q.rich=None;out.push(a);}}
        }
        let c=s.cell_mut(at);if c.v!=one{c.v=one;cache.drop(sheet,at);}if f.area!=size||f.wide!=wide{let mut g=(**f).clone();g.area=size;g.wide=wide;if f.mode==1&&f.wide!=wide{self.index_keep(sheet,at,g);}else if let Some(s)=self.sheet_mut(sheet){s.cell_mut(at).f=Some(Arc::new(g));}}
        for a in &out{cache.drop(sheet,*a);}out
    }
    /// A formula that can fill other cells is listed as such from now on.
    fn index_keep(&mut self,sheet:u32,at:At,g:Formula){let wide=g.wide;if let Some(s)=self.sheet_mut(sheet){s.cell_mut(at).f=Some(Arc::new(g));}if wide{self.index=None;}}

    // Rows, columns and sheets.
    /// Insert or take out rows or columns, everywhere they matter.
    pub fn shift(&mut self,sheet:u32,sh:&Shift)->Result<(),String>{
        let Some(s)=self.sheet(sheet) else{return Err("This sheet is gone.".into())};
        if sh.n>0{let u=s.drawn();let end=if sh.rows{u.r1 as i64}else{u.c1 as i64};let far=if sh.rows{ROWS}else{COLS} as i64;if s.rows.values().any(|r|!r.cells.is_empty())&&end>=sh.at as i64&&end+sh.n>=far{return Err("There is something in the last cells of this sheet, so there is no room to insert.".into());}}
        if sh.only.is_some(){for m in &s.merges{let (lo,hi)=if sh.rows{(m.c0,m.c1)}else{(m.r0,m.r1)};let (a,b)=sh.only.unwrap();let beyond=if sh.rows{m.r1}else{m.c1}>=sh.at;if beyond&&hi>=a&&lo<=b&&!(lo>=a&&hi<=b){return Err("Joined cells would be torn apart. Split them first.".into());}}for t in &s.tables{let (lo,hi)=if sh.rows{(t.rect.c0,t.rect.c1)}else{(t.rect.r0,t.rect.r1)};let (a,b)=sh.only.unwrap();let beyond=if sh.rows{t.rect.r1}else{t.rect.c1}>=sh.at;if beyond&&hi>=a&&lo<=b&&!(lo>=a&&hi<=b){return Err("A table would be torn apart. Insert or delete whole rows or columns.".into());}}}
        for p in &s.pivots{let w=p.whole();let edge=w.cells().filter(|a|a.0==w.r0||a.0==w.r1||a.1==w.c0||a.1==w.c1);let mut by=None;for a in edge{let d=sh.cell(a).map(|b|(b.0 as i64-a.0 as i64,b.1 as i64-a.1 as i64));if *by.get_or_insert(d)!=d{return Err(format!("The pivot table \u{201c}{}\u{201d} would be torn apart. Move it as a whole, or change its fields.",p.name));}}}
        if let Some(r)=self.torn(sheet,sh){return Err(format!("{} belongs to one array formula and changes only as a whole.",r.name()));}
        self.unspill(sheet);
        let s=self.sheet_mut(sheet).unwrap();let old=std::mem::take(&mut s.rows);
        if sh.rows&&sh.only.is_none(){for (r,row) in old{if let Some(q)=sh.cell((r,0)){s.rows.insert(q.0,row);}}
            // New rows look like the one above.
            if sh.n>0&&sh.at>0&&let Some(up)=s.rows.get(&(sh.at-1)).cloned(){let like=Row{cells:up.cells.iter().filter(|c|c.1.style>0).map(|(c,x)|(*c,Cell{style:x.style,..Cell::default()})).collect(),style:up.style,height:up.height.filter(|_|up.custom),custom:up.custom,level:up.level,..Row::default()};if !like.bare(){let like=Arc::new(like);for i in 0..sh.n as u32{s.rows.insert(sh.at+i,like.clone());}}}}
        else{for (r,row) in old{let moved=row.cells.iter().any(|c|sh.cell((r,c.0))!=Some((r,c.0)));if !moved{match s.rows.entry(r){std::collections::btree_map::Entry::Vacant(e)=>{e.insert(row);},std::collections::btree_map::Entry::Occupied(mut e)=>{let q=Arc::make_mut(e.get_mut());for (c,x) in &row.cells{*q.cell(*c,0)=x.clone();}q.height=row.height;q.custom=row.custom;q.hidden=row.hidden;q.style=row.style;q.level=row.level;q.folded=row.folded;}}continue;}
                {let q=s.row_mut(r);q.height=row.height;q.custom=row.custom;q.hidden=row.hidden;q.style=row.style;q.level=row.level;q.folded=row.folded;}for (c,x) in &row.cells{if let Some(p)=sh.cell((r,*c)){*s.row_mut(p.0).cell(p.1,0)=x.clone();}}
                if !sh.rows&&sh.n>0&&sh.at>0&&sh.only.is_none_or(|(a,b)|r>=a&&r<=b)&&let Some(l)=row.get(sh.at-1).filter(|l|l.style>0){for i in 0..sh.n as u32{s.row_mut(r).cell(sh.at+i,l.style);}}}}
        if !sh.rows&&sh.only.is_none(){let mut o=vec![];for k in std::mem::take(&mut s.cols){if let Some(r)=sh.rect(Rect{r0:0,r1:ROWS-1,c0:k.a,c1:k.b}){o.push(Column{a:r.c0,b:r.c1,..k});}}s.cols=o;if sh.n>0&&sh.at>0&&let Some(k)=s.column(sh.at-1).cloned(){let w=k.width;let st=k.style;s.change_column(sh.at,sh.at+sh.n as u32-1,&|c|{c.width=w;c.style=st;});}}
        s.merges=s.merges.iter().filter_map(|m|sh.rect(*m)).filter(|m|!m.single()).collect();let areas=|v:&[Rect]|->Vec<Rect>{v.iter().filter_map(|r|sh.rect(*r)).collect()};
        for r in &mut s.rules{r.areas=areas(&r.areas);}s.rules.retain(|r|!r.areas.is_empty());for r in &mut s.valid{r.areas=areas(&r.areas);}s.valid.retain(|r|!r.areas.is_empty());s.links=s.links.iter().filter_map(|l|sh.rect(l.area).map(|area|Link{area,..l.clone()})).collect();s.notes=std::mem::take(&mut s.notes).into_iter().filter_map(|(a,n)|sh.cell(a).map(|a|(a,n))).collect();
        if let Some(r)=s.filter.rect{let old=s.filter.cols.clone();match sh.rect(r){Some(q)=>{s.filter.cols=old.into_iter().filter_map(|(c,p)|sh.cell((r.r0,r.c0+c)).map(|a|(a.1-q.c0,p))).collect();s.filter.rect=Some(q);},None=>s.filter=Filter::default()}}
        let mut gone=vec![];for t in &mut s.tables{let r=t.rect;let Some(q)=sh.rect(r) else{gone.push(t.name.clone());continue;};if !sh.rows&&q.cols()!=r.cols()||!sh.rows&&sh.n<0{let mut cols=vec![];let mut crit=vec![];for c in q.c0..=q.c1{let was=(r.c0..=r.c1).find(|o|sh.cell((r.r0,*o)).is_some_and(|a|a.1==c));match was{Some(o)=>{if let Some(p)=t.criteria.iter().find(|k|k.0==o-r.c0){crit.push((c-q.c0,p.1.clone()));}cols.push(t.cols[(o-r.c0) as usize].clone());},None=>{let n=(1..).map(|i|format!("Column{i}")).find(|n|!t.cols.contains(n)&&!cols.contains(n)).unwrap();cols.push(n);}}}t.cols=cols;t.criteria=crit;}t.rect=q;}s.tables.retain(|t|!gone.contains(&t.name));
        let heads:Vec<(At,String)>=s.tables.iter().filter(|t|t.head).flat_map(|t|t.cols.iter().enumerate().map(|(i,n)|((t.rect.r0,t.rect.c0+i as u32),n.clone())).collect::<Vec<_>>()).collect();for (a,n) in heads{if s.cell(a).is_none_or(|c|c.v.is_empty()){s.cell_mut(a).v=Value::text(&n);}}
        s.pivots.retain_mut(|p|match (sh.cell(p.whole().start()),sh.rect(p.rect)){(Some(_),Some(r))=>{p.rect=r;true},_=>false});
        for i in &mut s.items{if i.hold<2{i.at=sh.cell(i.at).unwrap_or(if sh.rows{(sh.at,i.at.1)}else{(i.at.0,sh.at)});}}
        if sh.only.is_none(){let h=if sh.rows{&mut s.hold.0}else{&mut s.hold.1};if *h>0{if sh.n>0{if sh.at<*h{*h+=sh.n as u32;}}else{let end=sh.at as i64-sh.n;*h=(*h as i64-(end.min(*h as i64)-sh.at.min(*h) as i64)).max(0) as u32;}}let b=if sh.rows{&mut s.page.rows}else{&mut s.page.cols};*b=b.iter().filter_map(|r|{let a=if sh.rows{(*r,0)}else{(0,*r)};sh.cell(a).map(|q|if sh.rows{q.0}else{q.1})}).collect();}
        for (_,x) in &mut s.extra{*x=shift_xml(x,sh);}
        self.move_lists(&|s,r|if s==sheet{(s,sh.rect(r))}else{(s,Some(r))});self.rewrite(&|n,own|shifted(n,own,sheet,sh));self.restructure(true);self.recalc(true);Ok(())
    }
    /// The lists behind pivot tables follow their cells.
    pub fn move_lists(&mut self,f:&dyn Fn(u32,Rect)->(u32,Option<Rect>)){for i in 0..self.sheets.len(){for j in 0..self.sheets[i].pivots.len(){let p=&self.sheets[i].pivots[j];if let (Some(s),Some(r))=(p.source.sheet,p.source.rect){let n=f(s,r);if n!=(s,Some(r)){let q=&mut Arc::make_mut(&mut self.sheets[i]).pivots[j].source;q.sheet=Some(n.0);q.rect=n.1;}}}}}
    /// An array formula of the old kind that would be cut.
    fn torn(&self,sheet:u32,sh:&Shift)->Option<Rect>{let s=self.sheet(sheet)?;for (r,row) in &s.rows{for (c,x) in &row.cells{if let Some(f)=&x.f&&f.mode==2&&f.area!=(1,1){let q=Rect{r0:*r,c0:*c,r1:r+f.area.0-1,c1:c+f.area.1-1};if let Some(p)=sh.rect(q)&&(p.rows()!=q.rows()||p.cols()!=q.cols()){return Some(q);}if sh.only.is_some()&&sh.rect(q)==Some(q){let far=q.cells().any(|a|sh.cell(a)!=Some(a));if far{return Some(q);}}}}}None}
    /// Take back results that lie in cells of their own; they are filled in again afterwards.
    pub fn unspill(&mut self,sheet:u32){let Some(s)=self.sheet(sheet) else{return};let l:Vec<(At,Option<At>)>=s.rows.iter().flat_map(|(r,row)|row.cells.iter().filter(|c|c.1.from.is_some()||c.1.f.as_ref().is_some_and(|f|f.mode==1&&f.area!=(1,1))).map(|c|((*r,c.0),c.1.from))).collect();let keep:HashSet<At>=l.iter().filter_map(|(_,f)|*f).filter(|a|s.cell(*a).and_then(|c|c.f.as_ref()).is_some_and(|f|f.mode==2)).collect();let s=self.sheet_mut(sheet).unwrap();for (a,from) in l{if from.is_some_and(|f|keep.contains(&f)){let c=s.cell_mut(a);c.from=None;c.v=Value::Empty;continue;}let c=s.cell_mut(a);if from.is_some(){c.v=Value::Empty;c.from=None;}else if let Some(f)=&mut c.f{Arc::make_mut(f).area=(1,1);}}}
    /// Change every formula of the workbook.
    pub fn rewrite(&mut self,f:&dyn Fn(&Node,u32)->Option<Node>){
        let ids:Vec<u32>=self.sheets.iter().map(|s|s.id).collect();for id in ids{
            let s=self.sheet(id).unwrap();let mut new:Vec<(At,Node)>=vec![];for (r,row) in &s.rows{for (c,x) in &row.cells{if let Some(q)=&x.f&&let Some(n)=f(&q.node,id){new.push(((*r,*c),n));}}}
            let side=!s.rules.is_empty()||!s.valid.is_empty()||s.items.iter().any(|i|!i.data.is_empty());if new.is_empty()&&!side{continue;}
            let s=self.sheet_mut(id).unwrap();for (a,n) in new{if let Some(q)=&mut s.cell_mut(a).f{let q=Arc::make_mut(q);q.node=n;}}
            let one=|n:&mut Node|if let Some(q)=f(n,id){*n=q;};for r in &mut s.rules{match &mut r.test{Test::Cell(_,v)=>v.iter_mut().for_each(one),Test::Formula(n)=>one(n),Test::Scale(v)=>v.iter_mut().filter_map(|v|v.0.node.as_mut()).for_each(one),Test::Bar{lo,hi,..}=>[lo,hi].into_iter().filter_map(|v|v.node.as_mut()).for_each(one),Test::Icons{at,..}=>at.iter_mut().filter_map(|v|v.0.node.as_mut()).for_each(one),_=>{}}}
            for v in &mut s.valid{v.a.iter_mut().chain(v.b.iter_mut()).for_each(one);}for i in &mut s.items{i.data.iter_mut().flatten().flatten().for_each(one);}
        }
        if self.names.iter().any(|n|f(&n.node,0).is_some()){for n in Arc::make_mut(&mut self.names){if let Some(q)=f(&n.node,0){n.node=q;}}}
        self.index=None;
    }
    pub fn free_name(&self,base:&str)->String{(1..).map(|i|format!("{base}{i}")).find(|n|self.sheet_id(n).is_none()).unwrap()}
    pub fn add_sheet(&mut self,at:usize)->u32{let id=self.next;self.next+=1;let n=self.free_name("Sheet");let mut s=Sheet::new(id,&n);if let Some(b)=self.sheets.iter().find(|s|s.is_cells()){s.wide=b.wide;s.high=b.high;s.page.paper=b.page.paper;}self.sheets.insert(at.min(self.sheets.len()),Arc::new(s));id}
    pub fn check_name(&self,id:u32,n:&str)->Result<(),String>{if n.trim().is_empty(){return Err("Give the sheet a name.".into());}if n.chars().count()>31{return Err("A name can have up to 31 letters.".into());}if n.contains(['\\','/','?','*','[',']',':'])||n.starts_with('\'')||n.ends_with('\''){return Err("These characters cannot be used in the name of a sheet: \\ / ? * [ ] :".into());}if self.sheet_id(n).is_some_and(|i|i!=id){return Err("Another sheet has this name.".into());}Ok(())}
    pub fn remove_sheet(&mut self,id:u32)->Result<(),String>{if self.sheets.iter().filter(|s|s.state==0&&s.id!=id).count()==0{return Err("A workbook needs at least one sheet that is shown.".into());}self.rewrite(&|n,_|orphaned(n,id));let i=self.sheets.iter().position(|s|s.id==id).ok_or("This sheet is gone.")?;self.sheets.remove(i);Arc::make_mut(&mut self.names).retain(|n|n.sheet!=Some(id));if self.active>=self.sheets.len()||self.active>i{self.active=self.active.saturating_sub(1);}while self.sheets[self.active].state>0{self.active=(self.active+1)%self.sheets.len();}self.restructure(true);self.recalc(true);Ok(())}
    pub fn copy_sheet(&mut self,id:u32,at:usize)->Option<u32>{let s=self.sheet(id)?;if !s.is_cells(){return None;}let mut c=(**s).clone();let new=self.next;self.next+=1;c.id=new;c.part.clear();let base=c.name.strip_suffix(')').and_then(|n|n.rsplit_once(" (")).filter(|n|n.1.bytes().all(|b|b.is_ascii_digit())).map_or(c.name.clone(),|n|n.0.to_owned());c.name=(2..).map(|i|format!("{} ({i})",base.chars().take(26).collect::<String>())).find(|n|self.sheet_id(n).is_none())?;let mut names:Vec<String>=self.sheets.iter().flat_map(|s|s.tables.iter().map(|t|t.name.to_lowercase())).collect();let mut ids=self.sheets.iter().flat_map(|s|s.tables.iter().map(|t|t.id)).max().unwrap_or(0);for t in &mut c.tables{let b=t.name.clone();t.name=(2..).map(|i|format!("{b}_{i}")).find(|n|!names.contains(&n.to_lowercase())).unwrap();names.push(t.name.to_lowercase());ids+=1;t.id=ids;t.part.clear();}
        c.pivots.retain(|p|p.why.is_empty());for (k,p) in c.pivots.iter_mut().enumerate(){let own=p.source.name.is_empty()&&p.source.sheet==Some(id);if own{p.source.sheet=Some(new);}if p.records.is_none(){p.records=crate::pivot::stored(&self.pack,p).map(Arc::new);}p.part.clear();p.cache.clear();let n=self.pivot_name();let (a,b)=n.split_at(10);p.name=format!("{a}{}",b.parse::<usize>().unwrap_or(1)+k);}
        let own:Vec<Name>=self.names.iter().filter(|n|n.sheet==Some(id)).map(|n|Name{sheet:Some(new),node:change(&n.node,&mut|r|Some(Ref{sheet:if r.sheet==Some(id){Some(new)}else{r.sheet},..r.clone()})),..n.clone()}).collect();Arc::make_mut(&mut self.names).extend(own);self.sheets.insert(at.min(self.sheets.len()),Arc::new(c));self.restructure(true);self.recalc(true);Some(new)}
}
/// Move references in the newer parts of a file.
fn shift_xml(x:&str,sh:&Shift)->String{let mut o=String::new();let mut r=x;while let Some(i)=r.find("<xm:sqref>"){let (a,b)=r.split_at(i+10);o+=a;let e=b.find('<').unwrap_or(b.len());let v:Vec<String>=b[..e].split_whitespace().filter_map(Rect::read).filter_map(|q|sh.rect(q)).map(|q|q.name()).collect();o+=&if v.is_empty(){"A1".into()}else{v.join(" ")};r=&b[e..];}o+r}
pub fn tint(c:u32,t:f64)->u32{if t==0.0{return c;}let (h,s,l)=hsl(c);let l=if t<0.0{l*(1.0+t)}else{l*(1.0-t)+t};from_hsl(h,s,l)}
fn hsl(c:u32)->(f64,f64,f64){let [r,g,b]=[16,8,0].map(|s|(c>>s&255) as f64/255.0);let (hi,lo)=(r.max(g).max(b),r.min(g).min(b));let l=(hi+lo)/2.0;if hi==lo{return (0.0,0.0,l);}let d=hi-lo;let s=if l>0.5{d/(2.0-hi-lo)}else{d/(hi+lo)};let h=if hi==r{(g-b)/d+if g<b{6.0}else{0.0}}else if hi==g{(b-r)/d+2.0}else{(r-g)/d+4.0};(h/6.0,s,l)}
fn from_hsl(h:f64,s:f64,l:f64)->u32{let q=if l<0.5{l*(1.0+s)}else{l+s-l*s};let p=2.0*l-q;let f=|t:f64|{let t=t.rem_euclid(1.0);let v=if t<1.0/6.0{p+(q-p)*6.0*t}else if t<0.5{q}else if t<2.0/3.0{p+(q-p)*(2.0/3.0-t)*6.0}else{p};(v*255.0).round().clamp(0.0,255.0) as u32};if s==0.0{let v=(l*255.0).round().clamp(0.0,255.0) as u32;return v<<16|v<<8|v;}f(h+1.0/3.0)<<16|f(h)<<8|f(h-1.0/3.0)}

/// Which formulas must be worked out.
struct Run<'a>{x:&'a Index,/// 0 done, 1 waiting, 2 waiting for others.
    state:Vec<u8>,fired:Vec<bool>,list:Vec<u32>,open:Vec<u32>}
impl Run<'_>{
    fn dirty(&mut self,i:u32,_:&Book){if self.state[i as usize]==0{self.state[i as usize]=1;self.list.push(i);self.open.push(i);}}
    fn fire(&mut self,k:usize,b:&Book){if !self.fired[k]{self.fired[k]=true;let x=self.x;for i in &x.ranges[k].2{self.dirty(*i,b);}}}
    /// Everything that reads this cell.
    fn cell(&mut self,s:u32,a:At,b:&Book){let x=self.x;if let Some(l)=x.points.get(&(s,a)){for i in l{self.dirty(*i,b);}}for k in x.near.get(&(s,a.0/128)).into_iter().chain(x.tall.get(&s)).flatten(){if !self.fired[*k as usize]&&x.ranges[*k as usize].1.has(a){self.fire(*k as usize,b);}}}
    fn flow(&mut self,b:&Book){while let Some(i)=self.open.pop(){let (s,a)=self.x.f[i as usize];self.cell(s,a,b);if let Some(f)=b.sheet(s).and_then(|s|s.cell(a)).and_then(|c|c.f.as_ref())&&f.area!=(1,1){for p in (Rect{r0:a.0,c0:a.1,r1:a.0+f.area.0-1,c1:a.1+f.area.1-1}).cells(){self.cell(s,p,b);}}}}
}
type Places=Arc<HashMap<String,u32>>;
/// Ranges that many formulas read are collected only once.
#[derive(Default)]struct Cache{grids:RefCell<Vec<(u32,Rect,Arc<Grid>,Option<Places>)>>,used:RefCell<HashMap<u32,Rect>>}
impl Cache{fn drop(&self,s:u32,a:At){let out=self.used.borrow().get(&s).is_some_and(|r|!r.has(a));if out{self.used.borrow_mut().remove(&s);}self.grids.borrow_mut().retain(|g|g.0!=s||!g.1.has(a));}}
/// What formulas see while others are still waiting.
struct Eye<'a>{b:&'a Book,x:&'a Index,state:&'a [u8],need:RefCell<Vec<u32>>,cache:&'a Cache}
impl Eye<'_>{fn seen(&self,s:u32,a:At,c:&Cell){if c.f.is_none()&&c.from.is_none(){return;}if let Some(i)=self.x.by.get(&(s,c.from.unwrap_or(a)))&&self.state[*i as usize]>0{self.need.borrow_mut().push(*i);}}
    fn whole(&self,p:&Place)->Option<usize>{let g=self.cache.grids.borrow();g.iter().position(|g|g.0==p.sheet&&g.1==p.r)}}
impl Names for Eye<'_>{fn sheet_id(&self,n:&str)->Option<u32>{self.b.sheet_id(n)}fn sheet_name(&self,i:u32)->Option<String>{self.b.sheet_name(i)}}
impl World for Eye<'_>{
    fn get(&self,s:u32,a:At)->Value{let Some(c)=self.b.sheet(s).and_then(|s|s.cell(a)) else{return Value::Empty};self.seen(s,a,c);c.v.clone()}
    fn each(&self,s:u32,r:Rect,f:&mut dyn FnMut(At,&Value)){let Some(h)=self.b.sheet(s) else{return};for (y,row) in h.rows.range(r.r0..=r.r1){let i=row.cells.partition_point(|c|c.0<r.c0);for (x,c) in &row.cells[i..]{if *x>r.c1{break;}if c.v.is_empty()&&c.f.is_none(){continue;}self.seen(s,(*y,*x),c);f((*y,*x),&c.v);}}}
    fn used(&self,s:u32)->Rect{if let Some(r)=self.cache.used.borrow().get(&s){return *r;}let Some(h)=self.b.sheet(s) else{return Rect::one((0,0))};let r=h.used();self.cache.used.borrow_mut().insert(s,r);r}
    fn order(&self)->Vec<u32>{self.b.sheets.iter().map(|s|s.id).collect()}fn named(&self,s:Option<u32>,own:u32,n:&str)->Option<Arc<Node>>{self.b.name(s,own,n).map(Arc::new)}
    fn table(&self,n:&str)->Option<Known>{self.b.find_table(n).map(|(s,t)|known(s,t))}fn table_at(&self,s:u32,a:At)->Option<Known>{self.b.sheet(s)?.table_at(a).map(|t|known(s,t))}
    fn formula(&self,s:u32,a:At)->Option<String>{let f=self.b.sheet(s)?.cell(a)?.f.as_ref()?;Some(f.fixed.clone().unwrap_or_else(||text(&f.node,self.b,false)))}fn hidden(&self,s:u32,r:u32)->u8{self.b.sheet(s).and_then(|s|s.rows.get(&r)).map_or(0,|r|r.hidden)}
    fn spilled(&self,s:u32,a:At)->Option<Rect>{let c=self.b.sheet(s)?.cell(a)?;self.seen(s,a,c);let f=c.f.as_ref()?;Some(Rect{r0:a.0,c0:a.1,r1:a.0+f.area.0-1,c1:a.1+f.area.1-1})}fn format(&self,s:u32,a:At)->String{self.b.sheet(s).map_or("General".into(),|h|self.b.style(h.style_at(a)).num.to_string())}
    fn shared(&self,p:&Place)->Option<Arc<Grid>>{if p.r.count()<48||p.r.count()>4_000_000{return None;}if let Some(i)=self.whole(p){return Some(self.cache.grids.borrow()[i].2.clone());}let r=p.r;let mut g=Grid::new(r.rows() as usize,r.cols() as usize);let before=self.need.borrow().len();self.each(p.sheet,r,&mut|a,v|{let i=(a.0-r.r0) as usize*g.cols+(a.1-r.c0) as usize;g.v[i]=v.clone();});let g=Arc::new(g);if self.need.borrow().len()==before{let mut c=self.cache.grids.borrow_mut();if c.len()>=12{c.remove(0);}c.push((p.sheet,r,g.clone(),None));}Some(g)}
    fn first_of(&self,p:&Place,v:&Value)->Option<Option<usize>>{self.shared(p)?;let i=self.whole(p)?;let mut c=self.cache.grids.borrow_mut();let g=&mut c[i];let g2=g.2.clone();let m=g.3.get_or_insert_with(||{let mut m=HashMap::new();for (i,v) in g2.v.iter().enumerate(){if let Some(k)=key(v){m.entry(k).or_insert(i as u32);}}Arc::new(m)});Some(m.get(&key(v)?).map(|i|*i as usize))}
}
fn key(v:&Value)->Option<String>{match v{Value::Num(v)=>Some(format!("n{}",crate::number::plain(*v))),Value::Text(t)=>Some(format!("t{}",t.to_lowercase())),Value::Bool(b)=>Some(format!("b{b}")),_=>None}}
fn known(s:u32,t:&Table)->Known{Known{sheet:s,rect:t.rect,cols:t.cols.clone(),head:t.head,total:t.total}}
/// A single formula worked out as if it stood in a cell, for rules, names and previews.
impl Book{
    pub fn ask<T>(&self,sheet:u32,at:At,f:impl FnOnce(&Cx)->T)->T{let x=Index::default();let cache=Cache::default();let w=Eye{b:self,x:&x,state:&[],need:RefCell::new(vec![]),cache:&cache};let cx=Cx::new(&w,sheet,at,true);f(&cx)}
    pub fn value_of(&self,sheet:u32,at:At,n:&Node)->Value{self.ask(sheet,at,|cx|{let v=cx.eval(n);cx.first(&v)})}
}
#[cfg(test)]#[path="book_tests.rs"]mod tests;

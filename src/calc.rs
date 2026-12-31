//! Formulas: reading them, writing them back, and moving what they refer to.
use std::{fmt::Write,sync::Arc};
use crate::calc_fn::{self,Func};
/// Row and column, both from 0.
pub type At=(u32,u32);
pub const ROWS:u32=1<<20;pub const COLS:u32=1<<14;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash,PartialOrd,Ord)]pub struct Rect{pub r0:u32,pub c0:u32,pub r1:u32,pub c1:u32}
impl Rect{
    pub fn one(a:At)->Self{Self{r0:a.0,c0:a.1,r1:a.0,c1:a.1}}
    pub fn of(a:At,b:At)->Self{Self{r0:a.0.min(b.0),c0:a.1.min(b.1),r1:a.0.max(b.0),c1:a.1.max(b.1)}}
    pub fn has(&self,a:At)->bool{a.0>=self.r0&&a.0<=self.r1&&a.1>=self.c0&&a.1<=self.c1}
    pub fn inside(&self,o:&Rect)->bool{self.r0>=o.r0&&self.r1<=o.r1&&self.c0>=o.c0&&self.c1<=o.c1}
    pub fn meet(&self,o:&Rect)->Option<Rect>{let r=Rect{r0:self.r0.max(o.r0),c0:self.c0.max(o.c0),r1:self.r1.min(o.r1),c1:self.c1.min(o.c1)};(r.r0<=r.r1&&r.c0<=r.c1).then_some(r)}
    pub fn join(&self,o:&Rect)->Rect{Rect{r0:self.r0.min(o.r0),c0:self.c0.min(o.c0),r1:self.r1.max(o.r1),c1:self.c1.max(o.c1)}}
    pub fn rows(&self)->u32{self.r1-self.r0+1}pub fn cols(&self)->u32{self.c1-self.c0+1}pub fn count(&self)->u64{self.rows() as u64*self.cols() as u64}
    pub fn single(&self)->bool{self.r0==self.r1&&self.c0==self.c1}pub fn start(&self)->At{(self.r0,self.c0)}
    pub fn all_rows(&self)->bool{self.r0==0&&self.r1==ROWS-1}pub fn all_cols(&self)->bool{self.c0==0&&self.c1==COLS-1}
    pub fn cells(&self)->impl Iterator<Item=At>+use<>{let r=*self;(r.r0..=r.r1).flat_map(move|y|(r.c0..=r.c1).map(move|x|(y,x)))}
    pub fn name(&self)->String{if self.single(){cell_name(self.start())}else if self.all_rows(){format!("{}:{}",col_name(self.c0),col_name(self.c1))}else if self.all_cols(){format!("{}:{}",self.r0+1,self.r1+1)}else{format!("{}:{}",cell_name((self.r0,self.c0)),cell_name((self.r1,self.c1)))}}
    /// `A1`, `A1:B2`, `A:B` or `1:3`, with or without dollar signs.
    pub fn read(s:&str)->Option<Rect>{let s=s.replace('$',"");let (a,b)=s.split_once(':').unwrap_or((&s,&s));if let (Some(x),Some(y))=(read_cell(a),read_cell(b)){return Some(Rect::of(x,y));}if !s.contains(':'){return None;}
        if let (Some(x),Some(y))=(read_col(a),read_col(b)){return Some(Rect{r0:0,r1:ROWS-1,c0:x.min(y),c1:x.max(y)});}let n=|s:&str|s.parse::<u32>().ok().filter(|v|*v>0&&*v<=ROWS);let (x,y)=(n(a)?-1,n(b)?-1);Some(Rect{r0:x.min(y),r1:x.max(y),c0:0,c1:COLS-1})}
}
pub fn col_name(mut c:u32)->String{let mut s=String::new();loop{s.insert(0,(b'A'+(c%26) as u8) as char);if c<26{return s;}c=c/26-1;}}
pub fn read_col(s:&str)->Option<u32>{if s.is_empty()||s.len()>3||!s.chars().all(|c|c.is_ascii_alphabetic()){return None;}let v=s.to_ascii_uppercase().bytes().fold(0u32,|v,b|v*26+(b-b'A') as u32+1)-1;(v<COLS).then_some(v)}
pub fn cell_name(a:At)->String{format!("{}{}",col_name(a.1),a.0+1)}
pub fn read_cell(s:&str)->Option<At>{let n=s.find(|c:char|c.is_ascii_digit())?;let c=read_col(&s[..n])?;let d=&s[n..];if d.starts_with('0')||!d.bytes().all(|b|b.is_ascii_digit()){return None;}let r=d.parse::<u32>().ok()?;(r>0&&r<=ROWS).then(||(r-1,c))}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Fault{Null,Div,Value,Ref,Name,Num,Na,Spill,Calc,Loop}
pub const FAULTS:[(Fault,&str);10]=[(Fault::Null,"#NULL!"),(Fault::Div,"#DIV/0!"),(Fault::Value,"#VALUE!"),(Fault::Ref,"#REF!"),(Fault::Name,"#NAME?"),(Fault::Num,"#NUM!"),(Fault::Na,"#N/A"),(Fault::Spill,"#SPILL!"),(Fault::Calc,"#CALC!"),(Fault::Loop,"#LOOP!")];
impl Fault{pub fn text(self)->&'static str{FAULTS.iter().find(|f|f.0==self).unwrap().1}pub fn read(s:&str)->Option<Self>{FAULTS.iter().find(|f|f.1.eq_ignore_ascii_case(s)).map(|f|f.0)}
    pub fn why(self)->&'static str{match self{Fault::Null=>"The two ranges have no cell in common.",Fault::Div=>"A number is divided by zero or by an empty cell.",Fault::Value=>"A value has the wrong kind, for example text where a number is needed.",Fault::Ref=>"A cell this formula used is gone.",Fault::Name=>"A name or function is not known. Check the spelling, and put text in quotation marks.",Fault::Num=>"A number is too large, too small or not allowed here.",Fault::Na=>"The value looked for was not found.",Fault::Spill=>"The results need more cells, but some of them are not empty.",Fault::Calc=>"This calculation has no result.",Fault::Loop=>"This formula depends on its own result."}}}
#[derive(Clone,Debug,PartialEq,Default)]pub enum Value{#[default]Empty,Num(f64),Text(Arc<str>),Bool(bool),Err(Fault)}
impl Value{
    pub fn text(s:&str)->Self{Self::Text(s.into())}
    pub fn is_empty(&self)->bool{matches!(self,Self::Empty)}
    /// As text joined with &.
    pub fn plain(&self)->String{match self{Self::Empty=>String::new(),Self::Num(v)=>crate::number::plain(*v),Self::Text(t)=>t.to_string(),Self::Bool(b)=>if *b{"TRUE"}else{"FALSE"}.into(),Self::Err(e)=>e.text().into()}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Op{Eq,Ne,Lt,Le,Gt,Ge,Cat,Add,Sub,Mul,Div,Pow,Range,Union,Meet}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct Corner{pub row:u32,pub col:u32,pub ar:bool,pub ac:bool}
#[derive(Clone,Debug,PartialEq)]pub struct Ref{/// None is the sheet of the formula itself.
    pub sheet:Option<u32>,/// The last sheet of a reference through several sheets.
    pub to:Option<u32>,pub a:Corner,pub b:Option<Corner>,/// 1 whole columns, 2 whole rows.
    pub whole:u8}
impl Ref{pub fn rect(&self)->Rect{let b=self.b.unwrap_or(self.a);let r=Rect::of((self.a.row,self.a.col),(b.row,b.col));match self.whole{1=>Rect{r0:0,r1:ROWS-1,..r},2=>Rect{c0:0,c1:COLS-1,..r},_=>r}}}
/// `Table[[#Headers],[First]:[Last]]`. Bits of `part`: 1 all, 2 data, 4 headers, 8 totals, 16 this row.
#[derive(Clone,Debug,PartialEq)]pub struct Field{pub table:String,pub part:u8,pub from:Option<String>,pub to:Option<String>}
#[derive(Clone,Debug,PartialEq)]pub enum Node{Num(f64),Text(Arc<str>),Bool(bool),Err(Fault),Ref(Ref),Name(Option<u32>,String),Field(Field),/// Something from another file, kept as it is.
    Raw(String),Neg(Box<Node>),Plus(Box<Node>),Percent(Box<Node>),One(Box<Node>),Spill(Box<Node>),Bin(Op,Box<Node>,Box<Node>),Call(&'static Func,Vec<Node>),Unknown(String,Vec<Node>),Apply(Box<Node>,Vec<Node>),Array(Vec<Vec<Value>>),Paren(Box<Node>),Missing}
/// How formulas find sheets by name and the other way round.
pub trait Names{fn sheet_id(&self,name:&str)->Option<u32>;fn sheet_name(&self,id:u32)->Option<String>;}
struct P<'a>{c:Vec<char>,i:usize,w:&'a dyn Names,deep:u32}
type Res<T>=Result<T,String>;
/// Read a formula, without its equal sign.
pub fn parse(s:&str,w:&dyn Names)->Res<Node>{if s.chars().count()>16384{return Err("The formula is too long.".into());}let mut p=P{c:s.chars().collect(),i:0,w,deep:0};let n=p.expr(0)?;p.gap();if p.i<p.c.len(){return Err(format!("\u{201c}{}\u{201d} does not fit here.",p.c[p.i..].iter().take(12).collect::<String>()));}Ok(n)}
fn word(c:char)->bool{c.is_alphanumeric()||matches!(c,'_'|'.'|'\\'|'?')}
impl P<'_>{
    fn gap(&mut self)->bool{let i=self.i;while self.c.get(self.i).is_some_and(|c|c.is_whitespace()){self.i+=1;}self.i>i}
    fn at(&self,n:usize)->char{self.c.get(self.i+n).copied().unwrap_or('\0')}
    fn eat(&mut self,c:char)->bool{self.gap();if self.at(0)==c{self.i+=1;true}else{false}}
    fn need(&mut self,c:char)->Res<()>{if self.eat(c){Ok(())}else{Err(format!("A \u{201c}{c}\u{201d} is missing."))}}
    fn op(&mut self)->Option<(Op,u8,usize)>{self.gap();Some(match (self.at(0),self.at(1)){('<','>')=>(Op::Ne,1,2),('<','=')=>(Op::Le,1,2),('>','=')=>(Op::Ge,1,2),('=',_)=>(Op::Eq,1,1),('<',_)=>(Op::Lt,1,1),('>',_)=>(Op::Gt,1,1),('&',_)=>(Op::Cat,2,1),('+',_)=>(Op::Add,3,1),('-',_)=>(Op::Sub,3,1),('*',_)=>(Op::Mul,4,1),('/',_)=>(Op::Div,4,1),('^',_)=>(Op::Pow,5,1),_=>return None})}
    fn expr(&mut self,min:u8)->Res<Node>{
        self.deep+=1;if self.deep>200{return Err("The formula is nested too deeply.".into());}let mut l=self.unary()?;
        while let Some((o,p,n))=self.op(){if p<=min{break;}self.i+=n;let r=self.expr(p)?;l=Node::Bin(o,l.into(),r.into());}self.deep-=1;Ok(l)
    }
    fn unary(&mut self)->Res<Node>{self.gap();match self.at(0){'-'=>{self.i+=1;self.deep+=1;if self.deep>200{return Err("The formula is nested too deeply.".into());}let n=self.unary()?;self.deep-=1;Ok(Node::Neg(n.into()))},'+'=>{self.i+=1;Ok(Node::Plus(self.unary()?.into()))},'@'=>{self.i+=1;Ok(Node::One(self.unary()?.into()))},_=>{let mut n=self.refs()?;loop{self.gap();if self.at(0)=='%'{self.i+=1;n=Node::Percent(n.into());}else{return Ok(n);}}}}}
    /// Ranges put together with a colon or by a space between them.
    fn refs(&mut self)->Res<Node>{
        let mut n=self.colon()?;loop{let at=self.i;if self.gap()&&refers(&n)&&(self.at(0).is_alphabetic()||matches!(self.at(0),'$'|'\''|'(')){let r=self.colon()?;if refers(&r){n=Node::Bin(Op::Meet,n.into(),r.into());continue;}return Err("An operator is missing between two values.".into());}self.i=at;return Ok(n);}
    }
    fn colon(&mut self)->Res<Node>{let mut n=self.item()?;while self.at(0)==':'&&refers(&n){self.i+=1;let r=self.item()?;n=Node::Bin(Op::Range,n.into(),r.into());}Ok(n)}
    fn item(&mut self)->Res<Node>{
        let mut n=self.first()?;loop{match self.at(0){'#' if refers(&n)=>{self.i+=1;n=Node::Spill(n.into());},'(' if matches!(n,Node::Call(f,_) if f.name=="LAMBDA")||matches!(n,Node::Apply(..)|Node::Paren(_))=>{self.i+=1;let a=self.args()?;n=Node::Apply(n.into(),a);},_=>return Ok(n)}}
    }
    fn args(&mut self)->Res<Vec<Node>>{let mut v=vec![];if self.eat(')'){return Ok(v);}loop{self.gap();if matches!(self.at(0),','|')'){v.push(Node::Missing);}else{v.push(self.expr(0)?);}if self.eat(','){continue;}self.need(')')?;if v.len()>255{return Err("There are too many arguments.".into());}return Ok(v);}}
    fn first(&mut self)->Res<Node>{
        self.gap();let c=self.at(0);let from=self.i;
        match c{
            '\0'=>return Err("The formula is not finished.".into()),
            '('=>{self.i+=1;let mut n=self.expr(0)?;while self.eat(','){let r=self.expr(0)?;n=Node::Bin(Op::Union,n.into(),r.into());}self.need(')')?;return Ok(Node::Paren(n.into()));},
            '"'=>{let mut s=String::new();self.i+=1;loop{match self.at(0){'\0'=>return Err("A quotation mark is missing.".into()),'"' if self.at(1)=='"'=>{s.push('"');self.i+=2;},'"'=>{self.i+=1;return Ok(Node::Text(s.into()));},c=>{s.push(c);self.i+=1;}}}},
            '{'=>{self.i+=1;let mut rows=vec![vec![]];loop{self.gap();let neg=self.eat('-');let plus=!neg&&self.eat('+');self.gap();let v=match self.first()?{Node::Num(v)=>Value::Num(if neg{-v}else{v}),Node::Text(t) if !neg&&!plus=>Value::Text(t),Node::Bool(b)=>Value::Bool(b),Node::Err(e)=>Value::Err(e),_=>return Err("Only plain values can stand inside braces.".into())};rows.last_mut().unwrap().push(v);if self.eat(','){continue;}if self.eat(';'){rows.push(vec![]);continue;}self.need('}')?;break;}let n=rows[0].len();if rows.iter().any(|r|r.len()!=n){return Err("The rows inside the braces have different lengths.".into());}return Ok(Node::Array(rows));},
            '#'=>{for (f,s) in FAULTS{if self.c[from..].iter().take(s.len()).collect::<String>().eq_ignore_ascii_case(s){self.i+=s.len();return Ok(Node::Err(f));}}return Err("\u{201c}#\u{201d} does not fit here.".into());},
            '['=>return self.outside(from),'\''=>{let name=self.quoted()?;if self.at(0)!='!'{return Err("A \u{201c}!\u{201d} is missing after the sheet.".into());}self.i+=1;return self.on_sheet(&name,from);},_=>{}
        }
        if c.is_ascii_digit()||c=='.'&&self.at(1).is_ascii_digit(){if let Some(r)=self.rows(None){return Ok(r);}let mut j=self.i;while j<self.c.len()&&(self.c[j].is_ascii_digit()||self.c[j]=='.'){j+=1;}if j<self.c.len()&&matches!(self.c[j],'e'|'E'){let k=j+1+matches!(self.c.get(j+1),Some('+'|'-')) as usize;if self.c.get(k).is_some_and(|c|c.is_ascii_digit()){j=k;while j<self.c.len()&&self.c[j].is_ascii_digit(){j+=1;}}}let s:String=self.c[self.i..j].iter().collect();self.i=j;return s.parse().map(Node::Num).map_err(|_|format!("\u{201c}{s}\u{201d} is not a number."));}
        if c=='$'{return self.area(None).ok_or_else(||"The cell after the dollar sign is not known.".into());}
        if !(c.is_alphabetic()||matches!(c,'_'|'\\')){return Err(format!("\u{201c}{c}\u{201d} does not fit here."));}
        let mut j=self.i;while j<self.c.len()&&word(self.c[j]){j+=1;}let w:String=self.c[self.i..j].iter().collect();let next=self.c.get(j).copied().unwrap_or('\0');
        if next=='!'{self.i=j+1;return self.on_sheet(&w,from);}
        if next==':'{let mut k=j+1;while k<self.c.len()&&word(self.c[k]){k+=1;}if self.c.get(k)==Some(&'!')&&self.w.sheet_id(&w).is_some(){let l:String=self.c[j+1..k].iter().collect();self.i=k+1;return self.on_sheet(&format!("{w}:{l}"),from);}}
        if next=='('{self.i=j+1;let u=w.to_uppercase();let name=u.trim_start_matches("_XLFN.").trim_start_matches("_XLWS.").trim_start_matches("_XLUDF.");
            if name=="LET"||name=="LAMBDA"||calc_fn::find(name).is_some(){let f=calc_fn::find(name).unwrap();let a=self.args()?;if a.len()<f.min as usize||a.len()>f.max as usize{return Err(format!("{} needs {}: {}({}).",f.name,if a.len()<f.min as usize{"more arguments"}else{"fewer arguments"},f.name,f.args));}return Ok(if f.name=="SINGLE"&&a.len()==1{Node::One(a.into_iter().next().unwrap().into())}else if f.name=="ANCHORARRAY"&&a.len()==1{Node::Spill(a.into_iter().next().unwrap().into())}else{Node::Call(f,a)});}
            let a=self.args()?;return Ok(if u.starts_with("_XLPM.")||w.chars().next().is_some_and(|c|c.is_lowercase())&&!w.contains('.'){Node::Apply(Node::Name(None,bare(&w)).into(),a)}else{Node::Unknown(w,a)});}
        if next=='['{self.i=j;return self.field(&w);}
        if let Some(n)=self.area(None){return Ok(n);}
        self.i=j;match w.to_uppercase().as_str(){"TRUE"=>Ok(Node::Bool(true)),"FALSE"=>Ok(Node::Bool(false)),_=>Ok(Node::Name(None,bare(&w)))}
    }
    fn quoted(&mut self)->Res<String>{self.i+=1;let mut s=String::new();loop{match self.at(0){'\0'=>return Err("An apostrophe is missing.".into()),'\'' if self.at(1)=='\''=>{s.push('\'');self.i+=2;},'\''=>{self.i+=1;return Ok(s);},c=>{s.push(c);self.i+=1;}}}}
    /// The rest of something that lies in another file.
    fn outside(&mut self,from:usize)->Res<Node>{
        if self.at(0)=='['&&(self.at(1)=='@'||!self.c[self.i..].iter().take_while(|c|**c!=',').any(|c|*c=='!')){return self.field("");}
        while self.i<self.c.len()&&(word(self.at(0))||matches!(self.at(0),'['|']'|'!'|'$'|':'|'\''|' ')&&!(self.at(0)==' ')){if self.at(0)=='\''{self.quoted()?;}else{self.i+=1;}}Ok(Node::Raw(self.c[from..self.i].iter().collect()))
    }
    fn on_sheet(&mut self,name:&str,from:usize)->Res<Node>{
        if name.contains('['){return self.outside(from);}let (a,b)=match name.split_once(':'){Some((a,b))=>(a,Some(b)),None=>(name,None)};let Some(id)=self.w.sheet_id(a) else{if self.at(0)=='#'{return self.first();}return Err(format!("There is no sheet \u{201c}{a}\u{201d}."));};let to=match b{Some(b)=>Some(self.w.sheet_id(b).ok_or_else(||format!("There is no sheet \u{201c}{b}\u{201d}."))?),None=>None};
        if self.at(0)=='#'{return self.first();}if let Some(mut n)=self.rows(Some(id)).or_else(||self.area(Some(id))){if let Node::Ref(r)=&mut n{r.to=to;}return Ok(n);}
        let mut j=self.i;while j<self.c.len()&&word(self.c[j]){j+=1;}if j==self.i{return Err("A cell is missing after the sheet.".into());}let w:String=self.c[self.i..j].iter().collect();self.i=j;if self.at(0)=='['{return self.field(&w);}Ok(Node::Name(Some(id),w))
    }
    fn corner(&self,mut j:usize)->Option<(Corner,usize)>{let ac=self.c.get(j)==Some(&'$');if ac{j+=1;}let k=j;while self.c.get(j).is_some_and(|c|c.is_ascii_alphabetic()){j+=1;}let col=read_col(&self.c[k..j].iter().collect::<String>())?;let ar=self.c.get(j)==Some(&'$');if ar{j+=1;}let k=j;while self.c.get(j).is_some_and(|c|c.is_ascii_digit()){j+=1;}let d:String=self.c[k..j].iter().collect();if d.is_empty()||d.starts_with('0')||self.c.get(j).is_some_and(|c|word(*c)||*c=='('){return None;}let r=d.parse::<u32>().ok()?;(r<=ROWS).then(||(Corner{row:r-1,col,ar,ac},j))}
    fn area(&mut self,sheet:Option<u32>)->Option<Node>{
        if let Some((a,j))=self.corner(self.i){if self.c.get(j)==Some(&':')&&let Some((b,k))=self.corner(j+1){self.i=k;return Some(Node::Ref(Ref{sheet,to:None,a,b:Some(b),whole:0}));}self.i=j;return Some(Node::Ref(Ref{sheet,to:None,a,b:None,whole:0}));}
        // Whole columns.
        let col=|mut j:usize|{let ac=self.c.get(j)==Some(&'$');if ac{j+=1;}let k=j;while self.c.get(j).is_some_and(|c|c.is_ascii_alphabetic()){j+=1;}Some((Corner{row:0,col:read_col(&self.c[k..j].iter().collect::<String>())?,ar:false,ac},j))};
        let Some((a,j))=col(self.i) else{return self.rows(sheet)};if self.c.get(j)!=Some(&':'){return self.rows(sheet);}let (mut b,k)=col(j+1)?;if self.c.get(k).is_some_and(|c|word(*c)||*c=='('){return None;}b.row=ROWS-1;self.i=k;Some(Node::Ref(Ref{sheet,to:None,a,b:Some(b),whole:1}))
    }
    fn rows(&mut self,sheet:Option<u32>)->Option<Node>{
        let row=|mut j:usize|{let ar=self.c.get(j)==Some(&'$');if ar{j+=1;}let k=j;while self.c.get(j).is_some_and(|c|c.is_ascii_digit()){j+=1;}let v=self.c[k..j].iter().collect::<String>().parse::<u32>().ok().filter(|v|*v>0&&*v<=ROWS)?;Some((Corner{row:v-1,col:0,ar,ac:false},j))};
        let (a,j)=row(self.i)?;if self.c.get(j)!=Some(&':'){return None;}let (mut b,k)=row(j+1)?;if self.c.get(k).is_some_and(|c|word(*c)){return None;}b.col=COLS-1;self.i=k;Some(Node::Ref(Ref{sheet,to:None,a,b:Some(b),whole:2}))
    }
    /// The part of a table named in square brackets.
    fn field(&mut self,table:&str)->Res<Node>{
        let stop=||"A \u{201c}]\u{201d} is missing.".to_owned();self.i+=1;let mut f=Field{table:table.into(),part:0,from:None,to:None};let flag=|s:&str|match s.to_lowercase().as_str(){"#all"=>1,"#data"=>2,"#headers"=>4,"#totals"=>8,"#this row"=>16,_=>0u8};
        self.gap();if self.at(0)=='@'{self.i+=1;f.part=16;if self.at(0)==']'{self.i+=1;return Ok(Node::Field(f));}if self.at(0)!='['{f.from=Some(self.upto(']').ok_or_else(stop)?);return Ok(Node::Field(f));}}
        else if self.at(0)!='['{if self.at(0)==']'{self.i+=1;return Ok(Node::Field(f));}let s=self.upto(']').ok_or_else(stop)?;f.part=flag(&s);if f.part==0{f.from=Some(s);}return Ok(Node::Field(f));}
        loop{self.gap();if self.at(0)!='['{return Err(stop());}self.i+=1;let s=self.upto(']').ok_or_else(stop)?;let b=flag(&s);if b>0{f.part|=b;}else if f.from.is_none(){f.from=Some(s);}else{f.to=Some(s);}self.gap();match self.at(0){','|':'=>self.i+=1,']'=>{self.i+=1;return Ok(Node::Field(f));},_=>return Err(stop())}}
    }
    fn upto(&mut self,end:char)->Option<String>{let mut s=String::new();loop{match self.at(0){'\0'=>return None,'\''=>{s.push(self.at(1));self.i+=2;},c if c==end=>{self.i+=1;return Some(s.trim().to_owned());},c=>{s.push(c);self.i+=1;}}}}
}
fn bare(s:&str)->String{if s.len()>6&&s.get(..6).is_some_and(|p|p.eq_ignore_ascii_case("_xlpm.")){s[6..].into()}else{s.into()}}
fn refers(n:&Node)->bool{match n{Node::Ref(_)|Node::Name(..)|Node::Field(_)|Node::Spill(_)=>true,Node::Paren(n)=>refers(n),Node::Bin(o,..)=>matches!(o,Op::Range|Op::Union|Op::Meet),Node::Call(f,_)=>matches!(f.name,"INDEX"|"OFFSET"|"INDIRECT"|"CHOOSE"|"IF"|"XLOOKUP"),_=>false}}

/// A sheet name as it stands in a formula.
pub fn quoted(s:&str)->String{if s.is_empty()||s.chars().any(|c|!(c.is_alphanumeric()||c=='_'||c=='.'))||s.starts_with(|c:char|c.is_ascii_digit()||c=='.')||read_cell(s).is_some()||matches!(s.to_uppercase().as_str(),"R"|"C"|"RC"|"TRUE"|"FALSE")||read_col(s).is_some()&&s.len()<2{format!("'{}'",s.replace('\'',"''"))}else{s.into()}}
struct W<'a>{o:String,w:&'a dyn Names,/// In files newer functions carry a mark in front.
    file:bool,own:Vec<String>}
/// Write a formula, without its equal sign.
pub fn text(n:&Node,w:&dyn Names,file:bool)->String{let mut p=W{o:String::new(),w,file,own:vec![]};p.node(n);p.o}
fn power(o:Op)->u8{match o{Op::Eq|Op::Ne|Op::Lt|Op::Le|Op::Gt|Op::Ge=>1,Op::Cat=>2,Op::Add|Op::Sub=>3,Op::Mul|Op::Div=>4,Op::Pow=>5,_=>9}}
impl W<'_>{
    fn corner(&mut self,c:&Corner,whole:u8){if whole!=2{if c.ac{self.o.push('$');}self.o+=&col_name(c.col);}if whole!=1{if c.ar{self.o.push('$');}let _=write!(self.o,"{}",c.row+1);}}
    fn sheet(&mut self,a:Option<u32>,b:Option<u32>)->bool{let Some(a)=a else{return true};let Some(n)=self.w.sheet_name(a) else{self.o+="#REF!";return false;};match b.and_then(|b|self.w.sheet_name(b)){Some(m)=>{let both=format!("{n}:{m}");if quoted(&n)==n&&quoted(&m)==m{self.o+=&both;}else{let _=write!(self.o,"'{}'",both.replace('\'',"''"));}},None=>self.o+=&quoted(&n)}self.o.push('!');true}
    fn list(&mut self,a:&[Node]){self.o.push('(');for (i,n) in a.iter().enumerate(){if i>0{self.o.push(',');}self.node(n);}self.o.push(')');}
    fn node(&mut self,n:&Node){match n{
        Node::Num(v)=>{let s=crate::number::plain(*v);self.o+=&if s.parse::<f64>()==Ok(*v){s}else{format!("{v}")};},Node::Text(t)=>{let _=write!(self.o,"\"{}\"",t.replace('"',"\"\""));},Node::Bool(b)=>self.o+=if *b{"TRUE"}else{"FALSE"},Node::Err(e)=>self.o+=e.text(),
        Node::Ref(r)=>{if !self.sheet(r.sheet,r.to){return;}self.corner(&r.a,r.whole);if let Some(b)=&r.b{self.o.push(':');self.corner(b,r.whole);}},
        Node::Name(s,n)=>{if !self.sheet(*s,None){return;}if self.file&&self.own.iter().any(|o|o.eq_ignore_ascii_case(n)){self.o+="_xlpm.";}self.o+=n;},Node::Raw(s)=>self.o+=s,
        Node::Field(f)=>{let e=|s:&str|s.chars().flat_map(|c|if matches!(c,'['|']'|'#'|'\''){vec!['\'',c]}else{vec![c]}).collect::<String>();self.o+=&f.table;let mut v=vec![];if f.part==16&&!self.file{let _=write!(self.o,"[@{}]",match (&f.from,&f.to){(Some(a),Some(b))=>format!("[{}]:[{}]",e(a),e(b)),(Some(a),None)=>if a.chars().all(|c|c.is_alphanumeric()){a.clone()}else{format!("[{}]",e(a))},_=>String::new()});return;}for (b,s) in [(1,"#All"),(4,"#Headers"),(2,"#Data"),(8,"#Totals"),(16,"#This Row")]{if f.part&b>0{v.push(format!("[{s}]"));}}
            if let Some(a)=&f.from{v.push(match &f.to{Some(b)=>format!("[{}]:[{}]",e(a),e(b)),None=>format!("[{}]",e(a))});}self.o+=&match v.len(){0=>"[]".into(),1 if f.to.is_none()=>v.remove(0),_=>format!("[{}]",v.join(","))};},
        Node::Neg(a)=>{self.o.push('-');self.tight(a,6);},Node::Plus(a)=>{self.o.push('+');self.tight(a,6);},Node::Percent(a)=>{self.tight(a,6);self.o.push('%');},
        Node::One(a)=>if self.file{self.o+="_xlfn.SINGLE(";self.node(a);self.o.push(')');}else{self.o.push('@');self.tight(a,6);},Node::Spill(a)=>if self.file{self.o+="_xlfn.ANCHORARRAY(";self.node(a);self.o.push(')');}else{self.tight(a,9);self.o.push('#');},
        Node::Bin(o,a,b)=>{let p=power(*o);self.tight(a,p);self.o+=match o{Op::Eq=>"=",Op::Ne=>"<>",Op::Lt=>"<",Op::Le=>"<=",Op::Gt=>">",Op::Ge=>">=",Op::Cat=>"&",Op::Add=>"+",Op::Sub=>"-",Op::Mul=>"*",Op::Div=>"/",Op::Pow=>"^",Op::Range=>":",Op::Union=>",",Op::Meet=>" "};self.tight(b,p+1);},
        Node::Call(f,a)=>{if self.file{self.o+=f.mark();}self.o+=f.name;let had=self.own.len();if matches!(f.name,"LET"|"LAMBDA"){let n=a.len().saturating_sub(1);for (i,x) in a[..n].iter().enumerate(){if f.name=="LAMBDA"||i%2==0{if let Node::Name(None,s)=x{self.own.push(s.clone());}}}}self.list(a);self.own.truncate(had);},Node::Unknown(s,a)=>{self.o+=s;self.list(a);},Node::Apply(f,a)=>{self.node(f);self.list(a);},
        Node::Array(r)=>{self.o.push('{');for (i,r) in r.iter().enumerate(){if i>0{self.o.push(';');}for (j,v) in r.iter().enumerate(){if j>0{self.o.push(',');}match v{Value::Num(v)=>{let _=write!(self.o,"{v}");},Value::Text(t)=>{let _=write!(self.o,"\"{}\"",t.replace('"',"\"\""));},v=>self.o+=&v.plain()}}}self.o.push('}');},
        Node::Paren(a)=>{self.o.push('(');self.node(a);self.o.push(')');},Node::Missing=>{}
    }}
    fn tight(&mut self,n:&Node,p:u8){let low=match n{Node::Bin(o,..)=>power(*o)<p,Node::Neg(_)|Node::Plus(_)=>p>6,_=>false};if low{self.o.push('(');}self.node(n);if low{self.o.push(')');}}
}
/// The same formula with every reference changed; `None` makes it #REF!.
pub fn change(n:&Node,f:&mut dyn FnMut(&Ref)->Option<Ref>)->Node{
    let mut all=|v:&[Node],f:&mut dyn FnMut(&Ref)->Option<Ref>|v.iter().map(|n|change(n,f)).collect::<Vec<_>>();
    match n{Node::Ref(r)=>f(r).map_or(Node::Err(Fault::Ref),Node::Ref),Node::Neg(a)=>Node::Neg(change(a,f).into()),Node::Plus(a)=>Node::Plus(change(a,f).into()),Node::Percent(a)=>Node::Percent(change(a,f).into()),Node::One(a)=>Node::One(change(a,f).into()),Node::Spill(a)=>Node::Spill(change(a,f).into()),Node::Paren(a)=>Node::Paren(change(a,f).into()),Node::Bin(o,a,b)=>{let a=change(a,f);Node::Bin(*o,a.into(),change(b,f).into())},Node::Call(g,a)=>Node::Call(g,all(a,f)),Node::Unknown(s,a)=>Node::Unknown(s.clone(),all(a,f)),Node::Apply(g,a)=>{let g=change(g,f);Node::Apply(g.into(),all(a,f))},_=>n.clone()}
}
pub fn visit<'a>(n:&'a Node,f:&mut dyn FnMut(&'a Node)){f(n);match n{Node::Neg(a)|Node::Plus(a)|Node::Percent(a)|Node::One(a)|Node::Spill(a)|Node::Paren(a)=>visit(a,f),Node::Bin(_,a,b)=>{visit(a,f);visit(b,f);},Node::Call(_,a)|Node::Unknown(_,a)=>for x in a{visit(x,f);},Node::Apply(g,a)=>{visit(g,f);for x in a{visit(x,f);}},_=>{}}}
/// What a formula becomes when it is copied some rows and columns away.
pub fn copied(n:&Node,dr:i64,dc:i64)->Node{
    if dr==0&&dc==0{return n.clone();}let go=|c:&Corner,w:u8|{let r=if c.ar||w==1{c.row as i64}else{c.row as i64+dr};let k=if c.ac||w==2{c.col as i64}else{c.col as i64+dc};(r>=0&&r<ROWS as i64&&k>=0&&k<COLS as i64).then(||Corner{row:r as u32,col:k as u32,..*c})};
    change(n,&mut|r|Some(Ref{a:go(&r.a,r.whole)?,b:match &r.b{Some(b)=>Some(go(b,r.whole)?),None=>None},..r.clone()}))
}
/// Rows or columns put in (`n` above 0) or taken away (below 0) at `at`.
#[derive(Clone,Copy,Debug,PartialEq)]pub struct Shift{pub rows:bool,pub at:u32,pub n:i64,/// Only these columns or rows move, when single cells are put in.
    pub only:Option<(u32,u32)>}
impl Shift{
    fn span(&self,mut a:u32,mut b:u32,max:u32)->Option<(u32,u32)>{
        if self.n>0{let n=self.n as u32;if a>=self.at{a=a.saturating_add(n);}if b>=self.at{b=b.saturating_add(n).min(max-1);}return (a<max).then_some((a,b));}
        let n=(-self.n) as u32;let end=self.at+n;if a>=self.at&&b<end{return None;}if a>=end{a-=n;}else if a>=self.at{a=self.at;}if b>=end{b-=n;}else if b>=self.at{b=self.at.checked_sub(1)?;}Some((a,b))
    }
    /// Where a range ends up. Ranges that are only partly hit by single cells stay.
    pub fn rect(&self,r:Rect)->Option<Rect>{
        if let Some((a,b))=self.only{let (x,y)=if self.rows{(r.c0,r.c1)}else{(r.r0,r.r1)};if x<a||y>b{return Some(r);}}
        if self.rows{if r.all_rows(){return Some(r);}let (a,b)=self.span(r.r0,r.r1,ROWS)?;Some(Rect{r0:a,r1:b,..r})}else{if r.all_cols(){return Some(r);}let (a,b)=self.span(r.c0,r.c1,COLS)?;Some(Rect{c0:a,c1:b,..r})}
    }
    pub fn cell(&self,a:At)->Option<At>{self.rect(Rect::one(a)).map(|r|r.start())}
}
fn put(r:&Ref,q:Rect)->Ref{let mut o=r.clone();match &mut o.b{None=>{(o.a.row,o.a.col)=q.start();},Some(b)=>{let (up,left)=(o.a.row<=b.row,o.a.col<=b.col);(o.a.row,b.row)=if up{(q.r0,q.r1)}else{(q.r1,q.r0)};(o.a.col,b.col)=if left{(q.c0,q.c1)}else{(q.c1,q.c0)};}}if o.whole==1{o.a.row=0;}if o.whole==2{o.a.col=0;}o}
/// A formula on sheet `own` after `s` happened on sheet `sheet`; None when nothing changes.
pub fn shifted(n:&Node,own:u32,sheet:u32,s:&Shift)->Option<Node>{let mut hit=false;let v=change(n,&mut|r|{if r.sheet.unwrap_or(own)!=sheet||r.to.is_some(){return Some(r.clone());}let q=r.rect();let p=s.rect(q);if p!=Some(q){hit=true;}p.map(|p|put(r,p))});hit.then_some(v)}
/// A formula after the cells of `from` were moved elsewhere.
pub fn moved(n:&Node,own:u32,from:(u32,Rect),to:(u32,At))->Option<Node>{let mut hit=false;let v=change(n,&mut|r|{let q=r.rect();if r.to.is_some()||r.sheet.unwrap_or(own)!=from.0||!q.inside(&from.1){return Some(r.clone());}hit=true;let (dr,dc)=(to.1.0 as i64-from.1.r0 as i64,to.1.1 as i64-from.1.c0 as i64);let p=Rect{r0:(q.r0 as i64+dr) as u32,r1:(q.r1 as i64+dr) as u32,c0:(q.c0 as i64+dc) as u32,c1:(q.c1 as i64+dc) as u32};if p.r1>=ROWS||p.c1>=COLS{return None;}let mut o=put(r,p);o.sheet=if to.0==own&&r.sheet.is_none(){None}else{Some(to.0)};Some(o)});hit.then_some(v)}
/// A formula when a sheet is gone.
pub fn orphaned(n:&Node,sheet:u32)->Option<Node>{let mut hit=false;let v=change(n,&mut|r|{if r.sheet==Some(sheet)||r.to==Some(sheet){hit=true;None}else{Some(r.clone())}});hit.then_some(v)}
/// F4: the next way of holding a reference in place.
pub fn hold(s:&str)->Option<String>{let step=|p:&str|->Option<String>{let b=p.replace('$',"");let n=b.find(|c:char|c.is_ascii_digit()).unwrap_or(b.len());let (c,r)=b.split_at(n);if read_cell(&b).is_some(){let ac=p.starts_with('$');let ar=p.trim_start_matches('$').contains('$');Some(match (ac,ar){(false,false)=>format!("${c}${r}"),(true,true)=>format!("{c}${r}"),(false,true)=>format!("${c}{r}"),(true,false)=>b})}else if read_col(&b).is_some()||b.parse::<u32>().is_ok(){Some(if p.starts_with('$'){b}else{format!("${b}")})}else{None}};match s.split_once(':'){Some((a,b))=>Some(format!("{}:{}",step(a)?,step(b)?)),None=>step(s)}}

#[cfg(test)]mod tests{use super::*;
    pub struct Two;impl Names for Two{fn sheet_id(&self,n:&str)->Option<u32>{match n.to_lowercase().as_str(){"sheet1"=>Some(1),"my data"=>Some(2),"third"=>Some(3),_=>None}}fn sheet_name(&self,i:u32)->Option<String>{["Sheet1","My Data","Third"].get(i as usize-1).map(|s|s.to_string())}}
    #[test]fn formulas_are_read_and_written_back(){
        for s in ["1+2*3","(1+2)*3","-2^2","SUM(A1:B2,$C$3)","IF(A1>=10,\"a \"\"b\"\"\",FALSE)","'My Data'!A1+Sheet1!$B$2:C3","SUM(Sheet1:Third!A1)","A:A","$3:5","Table1[Sales]","Table1[[#Headers],[Sales]:[Cost]]","Table1[@Sales]","Table1[@[Unit price]]","[@Sales]*2","{1,2;-3,\"x\"}","SUM((A1:A3,C1:C3))","A1:C3 B2:D4","A1#","@A1:A3","10%","a&b","SUM(,1)","IFERROR(1/0,#N/A)","LET(x,5,x*2)","LAMBDA(x,x+1)(3)","INDEX(A1:A5,2):A7","1E+30","[1]Sheet9!$A$1+1","'[file.xlsx]Other sheet'!A1","2^-1","1-(2-3)","2*(3+4)%","PI()","NOW()-1","rate","XLOOKUP(A1,B:B,C:C)","-(1+2)","Sheet1!total"]{let n=parse(s,&Two).unwrap_or_else(|e|panic!("{s}: {e}"));assert_eq!(text(&n,&Two,false),s,"{n:?}");assert_eq!(parse(&text(&n,&Two,true),&Two).unwrap(),n,"{s} in a file");}
        for s in ["","1+","SUM(1","(1","\"abc","A1 5","SIN()","Nowhere!A1","{1,2;3}","1..2","=","'Sheet1'A1"]{assert!(parse(s,&Two).is_err(),"{s}");}
        assert_eq!(text(&parse("xlookup( a1 , b:b ,sheet1!c1)",&Two).unwrap(),&Two,true),"_xlfn.XLOOKUP(A1,B:B,Sheet1!C1)");assert_eq!(text(&parse("FILTER(A1:A2,LET(q,1,q))",&Two).unwrap(),&Two,true),"_xlfn._xlws.FILTER(A1:A2,_xlfn.LET(_xlpm.q,1,_xlpm.q))");
        assert!(parse(&"(".repeat(3000),&Two).is_err()&&parse(&"-".repeat(3000),&Two).is_err()&&parse(&"SUM(".repeat(2000),&Two).is_err());
    }
    #[test]fn references_follow_their_cells(){
        let go=|s:&str|parse(s,&Two).unwrap();let t=|n:&Node|text(n,&Two,false);
        assert_eq!(t(&copied(&go("A1+$B2+C$3+$D$4+E:E"),2,1)),"B3+$B4+D$3+$D$4+F:F");assert_eq!(t(&copied(&go("A1+B5"),-1,0)),"#REF!+B4");
        let ins=Shift{rows:true,at:2,n:3,only:None};let del=Shift{rows:true,at:2,n:-2,only:None};let s=|f:&str,x:&Shift|shifted(&go(f),1,1,x).map(|n|t(&n));
        assert_eq!(s("A2+A3+SUM(A1:A10)",&ins).unwrap(),"A2+A6+SUM(A1:A13)");assert_eq!(s("A1+'My Data'!A5",&ins),None);assert_eq!(s("A2+A3+A5+SUM(A1:A4)+SUM(A3:A4)+B:B",&del).unwrap(),"A2+#REF!+A3+SUM(A1:A2)+SUM(#REF!)+B:B");
        assert_eq!(s("C1+$D$1",&Shift{rows:false,at:2,n:-1,only:None}).unwrap(),"#REF!+$C$1");let part=Shift{rows:true,at:0,n:1,only:Some((0,1))};assert_eq!(s("A1+C1+SUM(A1:B2)+SUM(A1:C2)",&part).unwrap(),"A2+C1+SUM(A2:B3)+SUM(A1:C2)");
        assert_eq!(t(&moved(&go("A1+B2+SUM(A1:A2)+SUM(A1:A9)"),1,(1,Rect::read("A1:A3").unwrap()),(2,(4,4))).unwrap()),"'My Data'!E5+B2+SUM('My Data'!E5:E6)+SUM(A1:A9)");assert_eq!(t(&orphaned(&go("Third!A1+A1"),3).unwrap()),"#REF!+A1");
        assert_eq!(["A1","$A$1","A$1","$A1","A1:B2","C:C"].map(|s|hold(s).unwrap()),["$A$1","A$1","$A1","A1","$A$1:$B$2","$C:$C"]);
        assert_eq!((col_name(0),col_name(25),col_name(26),col_name(16383)),("A".into(),"Z".into(),"AA".into(),"XFD".into()));assert_eq!(read_cell("XFD1048576"),Some((ROWS-1,COLS-1)));assert!(read_cell("XFE1").is_none()&&read_cell("A0").is_none()&&read_cell("A1048577").is_none());assert_eq!(Rect::read("$B:C").unwrap().name(),"B:C");
    }
}

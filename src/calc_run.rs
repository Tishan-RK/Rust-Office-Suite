//! Working out formulas.
use std::{cell::{Cell,RefCell},cmp::Ordering,sync::Arc};
use crate::{calc::*,calc_fn};
#[derive(Clone,Debug,PartialEq)]pub struct Grid{pub rows:usize,pub cols:usize,pub v:Vec<Value>}
impl Grid{
    pub fn new(rows:usize,cols:usize)->Self{Self{rows,cols,v:vec![Value::Empty;rows*cols]}}
    pub fn from(rows:usize,cols:usize,mut f:impl FnMut(usize,usize)->Value)->Self{let mut v=Vec::with_capacity(rows*cols);for r in 0..rows{for c in 0..cols{v.push(f(r,c));}}Self{rows,cols,v}}
    pub fn at(&self,r:usize,c:usize)->&Value{&self.v[r*self.cols+c]}
    /// A single row or column serves for all others.
    pub fn wide(&self,r:usize,c:usize)->Value{let r=if self.rows==1{0}else{r};let c=if self.cols==1{0}else{c};if r<self.rows&&c<self.cols{self.at(r,c).clone()}else{Value::Err(Fault::Na)}}
    pub fn row(&self,r:usize)->&[Value]{&self.v[r*self.cols..(r+1)*self.cols]}
}
#[derive(Clone,Copy,Debug,PartialEq)]pub struct Place{pub sheet:u32,pub r:Rect}
#[derive(Clone,Debug)]pub enum V{One(Value),Grid(Arc<Grid>),Area(Vec<Place>),Fun(Arc<Lambda>)}
#[derive(Debug)]pub struct Lambda{pub names:Vec<String>,pub body:Node,vars:Vec<(String,V)>}
impl From<Value> for V{fn from(v:Value)->Self{V::One(v)}}impl From<f64> for V{fn from(v:f64)->Self{V::One(num(v))}}impl From<Fault> for V{fn from(v:Fault)->Self{V::One(Value::Err(v))}}
impl V{pub fn fault(&self)->Option<Fault>{if let V::One(Value::Err(e))=self{Some(*e)}else{None}}pub fn omitted(&self)->bool{matches!(self,V::One(Value::Empty))}}
pub fn num(v:f64)->Value{if v.is_finite(){Value::Num(v)}else{Value::Err(Fault::Num)}}
#[derive(Clone,Debug)]pub struct Table{pub sheet:u32,pub rect:Rect,pub cols:Vec<String>,pub head:bool,pub total:bool}
/// What formulas can see of a workbook.
pub trait World:Names{
    fn get(&self,sheet:u32,a:At)->Value;
    /// All cells of a range that are not empty, row by row.
    fn each(&self,sheet:u32,r:Rect,f:&mut dyn FnMut(At,&Value));
    fn used(&self,sheet:u32)->Rect;fn order(&self)->Vec<u32>;fn named(&self,sheet:Option<u32>,own:u32,name:&str)->Option<Arc<Node>>;fn table(&self,name:&str)->Option<Table>;fn table_at(&self,sheet:u32,a:At)->Option<Table>;
    fn formula(&self,sheet:u32,a:At)->Option<String>;/// 1 hidden by a filter, 2 hidden by hand.
    fn hidden(&self,sheet:u32,row:u32)->u8;fn spilled(&self,sheet:u32,a:At)->Option<Rect>;fn format(&self,sheet:u32,a:At)->String;fn old_dates(&self)->bool{false}
    /// All values of a range, kept for the next formula that asks for them.
    fn shared(&self,_:&Place)->Option<Arc<Grid>>{None}/// The first place of a value in a range, if ranges are kept.
    fn first_of(&self,_:&Place,_:&Value)->Option<Option<usize>>{None}
}
pub struct Cx<'a>{pub w:&'a dyn World,pub sheet:u32,pub at:At,/// Ranges are worked out cell by cell instead of being cut down to one cell.
    pub array:Cell<bool>,/// Whether that made a difference.
    pub mattered:Cell<bool>,vars:RefCell<Vec<(String,V)>>,deep:Cell<u32>,pub steps:Cell<u64>}
type A<'n>=&'n [Node];
impl<'a> Cx<'a>{
    pub fn new(w:&'a dyn World,sheet:u32,at:At,array:bool)->Self{Self{w,sheet,at,array:Cell::new(array),mattered:Cell::new(false),vars:RefCell::new(vec![]),deep:Cell::new(0),steps:Cell::new(0)}}
    pub fn eval(&self,n:&Node)->V{
        if self.deep.get()>1000{return Fault::Num.into();}self.deep.set(self.deep.get()+1);let v=self.go(n);self.deep.set(self.deep.get()-1);v
    }
    fn go(&self,n:&Node)->V{match n{
        Node::Num(v)=>V::One(Value::Num(*v)),Node::Text(t)=>V::One(Value::Text(t.clone())),Node::Bool(b)=>V::One(Value::Bool(*b)),Node::Err(e)=>(*e).into(),Node::Missing=>V::One(Value::Empty),Node::Paren(n)=>self.eval(n),
        Node::Ref(r)=>self.reference(r),Node::Array(r)=>V::Grid(Arc::new(Grid{rows:r.len(),cols:r[0].len(),v:r.iter().flatten().cloned().collect()})),
        Node::Name(s,n)=>{if s.is_none()&&let Some(v)=self.vars.borrow().iter().rev().find(|v|v.0.eq_ignore_ascii_case(n)){return v.1.clone();}match self.w.named(*s,self.sheet,n){Some(n)=>{let had=std::mem::take(&mut *self.vars.borrow_mut());let v=self.eval(&n);*self.vars.borrow_mut()=had;v},None=>Fault::Name.into()}},
        Node::Field(f)=>self.field(f),Node::Raw(_)=>Fault::Ref.into(),Node::Unknown(_,a)=>{for n in a{self.eval(n);}Fault::Name.into()},
        Node::Neg(a)=>self.lift1(self.eval(a),&|v|match to_num(v){Ok(v)=>num(-v),Err(e)=>Value::Err(e)}),Node::Plus(a)=>{let v=self.eval(a);if matches!(v,V::Area(_)){self.lift1(v,&|v|v.clone())}else{v}},Node::Percent(a)=>self.lift1(self.eval(a),&|v|match to_num(v){Ok(v)=>num(v/100.0),Err(e)=>Value::Err(e)}),
        Node::One(a)=>{let v=self.eval(a);V::One(self.cut(&v))},
        Node::Spill(a)=>match self.eval(a){V::Area(p) if p.len()==1=>match self.w.spilled(p[0].sheet,p[0].r.start()){Some(r)=>V::Area(vec![Place{sheet:p[0].sheet,r}]),None=>Fault::Ref.into()},_=>Fault::Ref.into()},
        // A long row of additions is worked out without going deeper each time.
        Node::Bin(..)=>{let mut chain=vec![];let mut n=n;while let Node::Bin(o,a,b)=n{chain.push((*o,b));n=a;}let mut x=self.eval(n);while let Some((o,b))=chain.pop(){let y=self.eval(b);x=match o{Op::Range|Op::Meet|Op::Union=>self.join(o,x,y),_=>if let (V::One(x),V::One(y))=(&x,&y){V::One(binary(o,x,y))}else{self.lift2(x,y,&|x,y|binary(o,x,y))}};}x},
        Node::Call(f,a)=>self.call(f,a),
        Node::Apply(f,a)=>{let v=self.eval(f);let V::Fun(l)=v else{return v.fault().unwrap_or(Fault::Name).into()};let a:Vec<V>=a.iter().map(|n|self.eval(n)).collect();self.apply(&l,a)}
    }}
    pub fn apply(&self,l:&Lambda,a:Vec<V>)->V{
        if a.len()>l.names.len(){return Fault::Value.into();}self.steps.set(self.steps.get()+1);if self.steps.get()>5_000_000{return Fault::Num.into();}
        let mut v=l.vars.clone();let mut a=a.into_iter();for n in &l.names{v.push((n.clone(),a.next().unwrap_or(V::One(Value::Empty))));}let had=std::mem::replace(&mut *self.vars.borrow_mut(),v);let r=self.eval(&l.body);*self.vars.borrow_mut()=had;r
    }
    fn reference(&self,r:&Ref)->V{
        let sheet=r.sheet.unwrap_or(self.sheet);let q=r.rect();if let Some(to)=r.to{let o=self.w.order();let (Some(a),Some(b))=(o.iter().position(|s|*s==sheet),o.iter().position(|s|*s==to)) else{return Fault::Ref.into()};return V::Area(o[a.min(b)..=a.max(b)].iter().map(|s|Place{sheet:*s,r:q}).collect());}
        V::Area(vec![Place{sheet,r:q}])
    }
    fn field(&self,f:&Field)->V{
        let Some(t)=(if f.table.is_empty(){self.w.table_at(self.sheet,self.at)}else{self.w.table(&f.table)}) else{return Fault::Name.into()};let find=|n:&str|t.cols.iter().position(|c|c.eq_ignore_ascii_case(n)||c.replace('\n'," ").eq_ignore_ascii_case(&n.replace('\n'," ")));
        let mut r=t.rect;if let Some(a)=&f.from{let Some(i)=find(a) else{return Fault::Ref.into()};let j=match &f.to{Some(b)=>match find(b){Some(j)=>j,None=>return Fault::Ref.into()},None=>i};r.c0=t.rect.c0+i.min(j) as u32;r.c1=t.rect.c0+i.max(j) as u32;}
        let data=(t.rect.r0+t.head as u32,t.rect.r1-(t.total&&t.rect.r1>t.rect.r0) as u32);let p=if f.part==0{2}else{f.part};if p&16>0{if self.sheet!=t.sheet||self.at.0<data.0||self.at.0>data.1{return Fault::Value.into();}r.r0=self.at.0;r.r1=self.at.0;}
        else{let mut a=u32::MAX;let mut b=0;if p&1>0{a=t.rect.r0;b=t.rect.r1;}if p&2>0{a=a.min(data.0);b=b.max(data.1);}if p&4>0{if !t.head{return Fault::Ref.into();}a=a.min(t.rect.r0);b=b.max(t.rect.r0);}if p&8>0{if !t.total{return Fault::Ref.into();}a=a.min(t.rect.r1);b=b.max(t.rect.r1);}if a>b{return Fault::Ref.into();}r.r0=a;r.r1=b;}
        V::Area(vec![Place{sheet:t.sheet,r}])
    }
    fn join(&self,o:Op,x:V,y:V)->V{
        if let Some(e)=x.fault().or(y.fault()){return e.into();}let (V::Area(mut a),V::Area(b))=(x,y) else{return Fault::Value.into()};match o{Op::Union=>{a.extend(b);V::Area(a)},Op::Range=>{if a.is_empty()||b.is_empty()||a[0].sheet!=b[0].sheet{return Fault::Ref.into();}V::Area(vec![Place{sheet:a[0].sheet,r:a.iter().chain(&b).map(|p|p.r).reduce(|x,y|x.join(&y)).unwrap()}])},
            _=>{let v:Vec<Place>=a.iter().flat_map(|p|b.iter().filter(|q|q.sheet==p.sheet).filter_map(|q|p.r.meet(&q.r)).map(|r|Place{sheet:p.sheet,r}).collect::<Vec<_>>()).collect();if v.is_empty(){Fault::Null.into()}else{V::Area(v)}}}
    }
    /// One value of a range: the one in the row or column of the formula.
    pub fn cut(&self,v:&V)->Value{match v{V::One(v)=>v.clone(),V::Grid(g)=>g.v.first().cloned().unwrap_or(Value::Err(Fault::Calc)),V::Fun(_)=>Value::Err(Fault::Calc),V::Area(p)=>{if p.len()!=1{return Value::Err(Fault::Value);}let (s,r)=(p[0].sheet,p[0].r);if r.single(){return self.w.get(s,r.start());}if r.c0==r.c1&&self.at.0>=r.r0&&self.at.0<=r.r1{return self.w.get(s,(self.at.0,r.c0));}if r.r0==r.r1&&self.at.1>=r.c0&&self.at.1<=r.c1{return self.w.get(s,(r.r0,self.at.1));}Value::Err(Fault::Value)}}}
    /// A range cut down to the part that has something in it.
    pub fn clip(&self,p:&Place)->Rect{let r=p.r;if r.count()<=4096{return r;}let u=self.w.used(p.sheet);Rect{r1:r.r1.min(u.r1.max(r.r0)),c1:r.c1.min(u.c1.max(r.c0)),..r}}
    pub fn grid(&self,v:&V)->Arc<Grid>{match v{V::Grid(g)=>g.clone(),V::One(v)=>Arc::new(Grid{rows:1,cols:1,v:vec![v.clone()]}),V::Fun(_)=>Arc::new(Grid{rows:1,cols:1,v:vec![Value::Err(Fault::Calc)]}),V::Area(p)=>{let Some(p0)=p.first() else{return Arc::new(Grid::new(1,1))};if p.len()>1{return Arc::new(Grid{rows:1,cols:1,v:vec![Value::Err(Fault::Value)]});}let r=self.clip(p0);if let Some(g)=self.w.shared(&Place{sheet:p0.sheet,r}){return g;}let mut g=Grid::new(r.rows() as usize,r.cols() as usize);self.w.each(p0.sheet,r,&mut|a,v|{let i=(a.0-r.r0) as usize*g.cols+(a.1-r.c0) as usize;g.v[i]=v.clone();});Arc::new(g)}}}
    /// Whether a value stands for several cells that are worked out one by one.
    fn many(&self,v:&V)->bool{match v{V::Grid(g)=>g.v.len()!=1,V::Area(p)=>p.len()!=1||!p[0].r.single(),_=>false}}
    fn wide(&self,v:&V)->bool{if !self.many(v){return false;}if matches!(v,V::Area(_)){self.mattered.set(true);return self.array.get();}self.mattered.set(true);true}
    fn lift1(&self,a:V,f:&dyn Fn(&Value)->Value)->V{if self.wide(&a){let g=self.grid(&a);V::Grid(Arc::new(Grid{rows:g.rows,cols:g.cols,v:g.v.iter().map(f).collect()}))}else{V::One(f(&self.cut(&a)))}}
    fn lift2(&self,a:V,b:V,f:&dyn Fn(&Value,&Value)->Value)->V{let (x,y)=(self.wide(&a),self.wide(&b));if !x&&!y{return V::One(f(&self.cut(&a),&self.cut(&b)));}let one=|v:&V,w:bool|if w{self.grid(v)}else{Arc::new(Grid{rows:1,cols:1,v:vec![self.cut(v)]})};let (g,h)=(one(&a,x),one(&b,y));V::Grid(Arc::new(Grid::from(g.rows.max(h.rows),g.cols.max(h.cols),|r,c|{f(&g.wide(r,c),&h.wide(r,c))})))}
    fn call(&self,f:&'static calc_fn::Func,a:A)->V{
        if f.mask.starts_with('l'){return self.lazy(f.name,a);}
        if !self.array.get()&&calc_fn::ARRAYS.contains(&f.name){let had=self.mattered.get();self.array.set(true);let v=self.call(f,a);self.array.set(false);self.mattered.set(had);return v;}
        let mut v:Vec<V>=a.iter().map(|n|self.eval(n)).collect();let mut size=None;
        for (i,x) in v.iter_mut().enumerate(){if f.kind(i)!='s'{continue;}if self.wide(x){let g=self.grid(x);let s=size.get_or_insert((1,1));s.0=s.0.max(g.rows);s.1=s.1.max(g.cols);*x=V::Grid(g);}else if !matches!(x,V::Fun(_)){*x=V::One(self.cut(x));}}
        let Some((rows,cols))=size else{return calc_fn::run(self,f.name,&v)};
        V::Grid(Arc::new(Grid::from(rows,cols,|r,c|{let w:Vec<V>=v.iter().enumerate().map(|(i,x)|if f.kind(i)=='s'&&let V::Grid(g)=x{V::One(g.wide(r,c))}else{x.clone()}).collect();let v=calc_fn::run(self,f.name,&w);self.first(&v)})))
    }
    /// The first of several values, as a result inside a table.
    pub fn first(&self,v:&V)->Value{match v{V::Area(p) if p.len()==1=>self.w.get(p[0].sheet,p[0].r.start()),v=>self.cut(v)}}
    fn cond(&self,v:&Value)->Result<bool,Fault>{match v{Value::Bool(b)=>Ok(*b),Value::Num(v)=>Ok(*v!=0.0),Value::Empty=>Ok(false),Value::Err(e)=>Err(*e),Value::Text(t)=>match t.to_lowercase().as_str(){"true"=>Ok(true),"false"=>Ok(false),_=>Err(Fault::Value)}}}
    fn lazy(&self,name:&str,a:A)->V{
        let done=|v:V|if v.omitted(){V::One(Value::Num(0.0))}else{v};
        match name{
            "IF"=>{let c=self.eval(&a[0]);if self.wide(&c){let g=self.grid(&c);let b:Vec<Arc<Grid>>=[1,2].map(|i|a.get(i).map_or(Arc::new(Grid{rows:1,cols:1,v:vec![Value::Bool(false)]}),|n|self.grid(&self.eval(n)))).to_vec();return V::Grid(Arc::new(Grid::from(g.rows.max(b[0].rows).max(b[1].rows),g.cols.max(b[0].cols).max(b[1].cols),|r,k|match self.cond(&g.wide(r,k)){Ok(t)=>b[!t as usize].wide(r,k),Err(e)=>Value::Err(e)})));}
                match self.cond(&self.cut(&c)){Err(e)=>e.into(),Ok(true)=>done(self.eval(&a[1])),Ok(false)=>a.get(2).map_or(V::One(Value::Bool(false)),|n|done(self.eval(n)))}},
            "IFS"=>{if a.len()%2>0{return Fault::Na.into();}for p in a.chunks(2){let c=self.eval(&p[0]);if self.wide(&c){let g=self.grid(&c);let all:Vec<(Arc<Grid>,Arc<Grid>)>=a.chunks(2).map(|p|(self.grid(&self.eval(&p[0])),self.grid(&self.eval(&p[1])))).collect();return V::Grid(Arc::new(Grid::from(g.rows,g.cols,|r,k|{for (c,v) in &all{match self.cond(&c.wide(r,k)){Ok(true)=>return v.wide(r,k),Err(e)=>return Value::Err(e),_=>{}}}Value::Err(Fault::Na)})));}match self.cond(&self.cut(&c)){Err(e)=>return e.into(),Ok(true)=>return done(self.eval(&p[1])),_=>{}}}Fault::Na.into()},
            "IFERROR"|"IFNA"=>{let bad=|v:&Value|matches!(v,Value::Err(e) if name=="IFERROR"||*e==Fault::Na);let v=self.eval(&a[0]);if self.wide(&v){let g=self.grid(&v);if !g.v.iter().any(bad){return V::Grid(g);}let o=self.grid(&self.eval(&a[1]));return V::Grid(Arc::new(Grid::from(g.rows,g.cols,|r,c|{let v=g.at(r,c);if bad(v){o.wide(r,c)}else{v.clone()}})));}let c=self.cut(&v);if bad(&c){done(self.eval(&a[1]))}else if c.is_empty(){V::One(Value::Num(0.0))}else if matches!(v,V::Fun(_)){v}else{V::One(c)}},
            "CHOOSE"=>{let i=self.eval(&a[0]);if self.wide(&i){let g=self.grid(&i);let all:Vec<Arc<Grid>>=a[1..].iter().map(|n|self.grid(&self.eval(n))).collect();let rows=all.iter().map(|g|g.rows).max().unwrap_or(1).max(g.rows);let cols=all.iter().map(|g|g.cols).max().unwrap_or(1).max(g.cols);return V::Grid(Arc::new(Grid::from(rows,cols,|r,c|match to_num(&g.wide(r,c)){Ok(k) if k>=1.0&&k<all.len() as f64+1.0=>all[k as usize-1].wide(r,c),Ok(_)=>Value::Err(Fault::Value),Err(e)=>Value::Err(e)})));}match to_num(&self.cut(&i)){Err(e)=>e.into(),Ok(k) if k>=1.0&&k<a.len() as f64=>done(self.eval(&a[k as usize])),_=>Fault::Value.into()}},
            "SWITCH"=>{let v=self.cut(&self.eval(&a[0]));if let Value::Err(e)=v{return e.into();}let mut i=1;while i+1<a.len(){let c=self.cut(&self.eval(&a[i]));if let Value::Err(e)=c{return e.into();}if compare(&v,&c)==Ordering::Equal{return done(self.eval(&a[i+1]));}i+=2;}if i<a.len(){done(self.eval(&a[i]))}else{Fault::Na.into()}},
            "LET"=>{if a.len()%2==0{return Fault::Value.into();}let had=self.vars.borrow().len();for p in a[..a.len()-1].chunks(2){let Node::Name(None,n)=&p[0] else{self.vars.borrow_mut().truncate(had);return Fault::Name.into()};let v=self.eval(&p[1]);self.vars.borrow_mut().push((n.clone(),v));}let r=self.eval(&a[a.len()-1]);self.vars.borrow_mut().truncate(had);r},
            "LAMBDA"=>{let mut names=vec![];for n in &a[..a.len()-1]{let Node::Name(None,n)=n else{return Fault::Value.into()};names.push(n.clone());}V::Fun(Arc::new(Lambda{names,body:a[a.len()-1].clone(),vars:self.vars.borrow().clone()}))},
            _=>{let v:Vec<V>=a.iter().map(|n|self.eval(n)).collect();let Some(V::Fun(l))=v.last().cloned() else{return v.iter().find_map(|v|v.fault()).unwrap_or(Fault::Value).into()};let one=|v:&Value|V::One(v.clone());
                match name{
                    "MAP"=>{let g:Vec<Arc<Grid>>=v[..v.len()-1].iter().map(|v|self.grid(v)).collect();let (r,c)=(g.iter().map(|g|g.rows).max().unwrap(),g.iter().map(|g|g.cols).max().unwrap());self.mattered.set(true);V::Grid(Arc::new(Grid::from(r,c,|r,c|self.first(&self.apply(&l,g.iter().map(|g|one(&g.wide(r,c))).collect())))))},
                    "REDUCE"=>{let mut x=v[0].clone();for i in &self.grid(&v[1]).v{x=self.apply(&l,vec![x,one(i)]);}x},"SCAN"=>{let mut x=v[0].clone();let g=self.grid(&v[1]);self.mattered.set(true);V::Grid(Arc::new(Grid::from(g.rows,g.cols,|r,c|{x=self.apply(&l,vec![x.clone(),one(g.at(r,c))]);self.first(&x)})))},
                    "BYROW"=>{let g=self.grid(&v[0]);self.mattered.set(true);V::Grid(Arc::new(Grid::from(g.rows,1,|r,_|self.first(&self.apply(&l,vec![V::Grid(Arc::new(Grid{rows:1,cols:g.cols,v:g.row(r).to_vec()}))])))))},"BYCOL"=>{let g=self.grid(&v[0]);self.mattered.set(true);V::Grid(Arc::new(Grid::from(1,g.cols,|_,c|self.first(&self.apply(&l,vec![V::Grid(Arc::new(Grid::from(g.rows,1,|r,_|g.at(r,c).clone())))])))))},
                    _=>{let n=|v:&V|to_num(&self.cut(v)).ok().filter(|v|*v>=1.0&&*v<=100000.0).map(|v|v as usize);let (Some(r),Some(c))=(n(&v[0]),n(&v[1])) else{return Fault::Value.into()};if r*c>1_000_000{return Fault::Num.into();}self.mattered.set(true);V::Grid(Arc::new(Grid::from(r,c,|r,c|self.first(&self.apply(&l,vec![(r as f64+1.0).into(),(c as f64+1.0).into()])))))}
                }}
        }
    }
}
/// A value as a number, the way arithmetic takes it.
pub fn to_num(v:&Value)->Result<f64,Fault>{match v{Value::Num(v)=>Ok(*v),Value::Empty=>Ok(0.0),Value::Bool(b)=>Ok(*b as u8 as f64),Value::Err(e)=>Err(*e),Value::Text(t)=>crate::number::typed(t).map(|v|v.0).ok_or(Fault::Value)}}
fn kind(v:&Value)->u8{match v{Value::Empty=>0,Value::Num(_)=>1,Value::Text(_)=>2,Value::Bool(_)=>3,Value::Err(_)=>4}}
pub fn fold(a:&str,b:&str)->Ordering{if a.is_ascii()&&b.is_ascii(){return a.bytes().map(|c|c.to_ascii_lowercase()).cmp(b.bytes().map(|c|c.to_ascii_lowercase()));}a.to_lowercase().cmp(&b.to_lowercase())}
/// The order of values: numbers, texts, FALSE, TRUE. An empty cell equals 0, "" and FALSE.
pub fn compare(a:&Value,b:&Value)->Ordering{match (a,b){(Value::Num(x),Value::Num(y))=>if close(*x,*y){Ordering::Equal}else{x.partial_cmp(y).unwrap_or(Ordering::Equal)},(Value::Text(x),Value::Text(y))=>fold(x,y),(Value::Bool(x),Value::Bool(y))=>x.cmp(y),(Value::Empty,Value::Empty)=>Ordering::Equal,(Value::Empty,y)=>match y{Value::Num(_)=>compare(&Value::Num(0.0),y),Value::Text(t)=>if t.is_empty(){Ordering::Equal}else{Ordering::Less},Value::Bool(b)=>false.cmp(b),_=>Ordering::Less},(_,Value::Empty)=>compare(b,a).reverse(),_=>kind(a).cmp(&kind(b))}}
fn close(a:f64,b:f64)->bool{a==b||(a-b).abs()<=a.abs().max(b.abs())*4e-16}
/// Differences that are only rounding are nothing.
pub fn add(a:f64,b:f64)->f64{let s=a+b;if s!=0.0&&s.abs()<a.abs().max(b.abs())*1.2e-15{0.0}else{s}}
pub fn binary(o:Op,a:&Value,b:&Value)->Value{
    if let Value::Err(e)=a{return Value::Err(*e);}if let Value::Err(e)=b{return Value::Err(*e);}
    let c=||compare(a,b);match o{Op::Eq=>return Value::Bool(c().is_eq()),Op::Ne=>return Value::Bool(c().is_ne()),Op::Lt=>return Value::Bool(c().is_lt()),Op::Le=>return Value::Bool(c().is_le()),Op::Gt=>return Value::Bool(c().is_gt()),Op::Ge=>return Value::Bool(c().is_ge()),Op::Cat=>{let s=a.plain()+&b.plain();return if s.len()>131068{Value::Err(Fault::Value)}else{Value::Text(s.into())};},_=>{}}
    let (x,y)=match (to_num(a),to_num(b)){(Ok(x),Ok(y))=>(x,y),(Err(e),_)|(_,Err(e))=>return Value::Err(e)};
    match o{Op::Add=>num(add(x,y)),Op::Sub=>num(add(x,-y)),Op::Mul=>num(x*y),Op::Div=>if y==0.0{Value::Err(Fault::Div)}else{num(x/y)},Op::Pow=>power(x,y),_=>Value::Err(Fault::Value)}
}
pub fn power(x:f64,y:f64)->Value{if x==0.0&&y==0.0{Value::Err(Fault::Num)}else if x==0.0&&y<0.0{Value::Err(Fault::Div)}else if x<0.0&&y.fract()!=0.0{let r=1.0/y;if (r-r.round()).abs()<1e-10&&r.round()%2.0!=0.0{num(-(-x).powf(y))}else{Value::Err(Fault::Num)}}else{num(x.powf(y))}}

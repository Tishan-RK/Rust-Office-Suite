use super::*;use std::collections::BTreeMap;
struct W{c:BTreeMap<At,Value>,f:BTreeMap<At,String>}
impl Names for W{fn sheet_id(&self,n:&str)->Option<u32>{["Sheet1","My Data"].iter().position(|s|s.eq_ignore_ascii_case(n)).map(|i|i as u32+1)}fn sheet_name(&self,i:u32)->Option<String>{["Sheet1","My Data"].get(i as usize-1).map(|s|s.to_string())}}
impl World for W{
    fn get(&self,s:u32,a:At)->Value{if s!=1{return Value::Empty;}self.c.get(&a).cloned().unwrap_or(Value::Empty)}
    fn each(&self,s:u32,r:Rect,f:&mut dyn FnMut(At,&Value)){if s==1{for (a,v) in &self.c{if r.has(*a){f(*a,v);}}}}
    fn used(&self,_:u32)->Rect{Rect{r0:0,c0:0,r1:20,c1:10}}fn order(&self)->Vec<u32>{vec![1,2]}
    fn named(&self,_:Option<u32>,_:u32,n:&str)->Option<Arc<Node>>{n.eq_ignore_ascii_case("rate").then(||Arc::new(Node::Num(0.25)))}
    fn table(&self,n:&str)->Option<Table>{(n=="Sales").then(||Table{sheet:1,rect:Rect{r0:0,c0:0,r1:5,c1:2},cols:vec!["Name".into(),"Area".into(),"Sum".into()],head:true,total:false})}fn table_at(&self,_:u32,_:At)->Option<Table>{self.table("Sales")}
    fn formula(&self,_:u32,a:At)->Option<String>{self.f.get(&a).cloned()}fn hidden(&self,_:u32,_:u32)->u8{0}fn spilled(&self,_:u32,_:At)->Option<Rect>{None}fn format(&self,_:u32,_:At)->String{"General".into()}
}
fn world()->W{
    let mut c=BTreeMap::new();let mut put=|a:&str,v:Value|{c.insert(read_cell(a).unwrap(),v);};let t=|s:&str|Value::text(s);let n=Value::Num;
    for (i,(a,b,d)) in [("Name","Area","Sum"),("Ann","North","10"),("Bob","South","20"),("Cid","North","30"),("Dan","West","40"),("Eve","North","55.5")].iter().enumerate(){put(&format!("A{}",i+1),t(a));put(&format!("B{}",i+1),t(b));put(&format!("C{}",i+1),d.parse().map(Value::Num).unwrap_or(t(d)));}
    for (i,v) in [1.0,2.0,4.0,7.0,9.0].iter().enumerate(){put(&format!("E{}",i+1),n(*v));put(&format!("F{}",i+1),n(v*v+1.0));}
    put("G1",t("5"));put("G2",Value::Bool(true));put("G3",n(3.0));put("G5",Value::Err(Fault::Na));for (i,v) in [-1000.0,300.0,420.0,680.0].iter().enumerate(){put(&format!("H{}",i+1),n(*v));}
    let mut f=BTreeMap::new();f.insert(read_cell("C6").unwrap(),"SUBTOTAL(9,C1:C2)".to_string());W{c,f}
}
fn show(v:&V,cx:&Cx)->String{match v{V::One(Value::Num(v))=>number::plain((v*1e10).round()/1e10),V::One(Value::Empty)=>"0".into(),V::One(v)=>v.plain(),v@(V::Area(_)|V::Grid(_))=>{let g=cx.grid(v);(0..g.rows).map(|r|g.row(r).iter().map(|v|if let Value::Num(v)=v{number::plain((v*1e10).round()/1e10)}else{v.plain()}).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join(";")},V::Fun(_)=>"fn".into()}}
fn go(w:&W,f:&str)->String{let n=match parse(f,w){Ok(n)=>n,Err(e)=>return format!("parse {e:?}")};let cx=Cx::new(w,1,(9,9),true);let v=cx.eval(&n);show(&v,&cx)}
#[test]fn known_results(){let w=world();let mut bad=0;for l in include_str!("calc_cases.txt").lines().filter(|l|!l.is_empty()&&!l.starts_with('\'')){let (f,want)=l.rsplit_once(" -> ").unwrap();let got=go(&w,f);if got!=want{bad+=1;println!("{f}\n   got {got}\n  want {want}");}}assert_eq!(bad,0);}
#[test]fn old_formulas_take_one_cell(){let w=world();let one=|f:&str,at:&str|{let n=parse(f,&w).unwrap();let cx=Cx::new(&w,1,read_cell(at).unwrap(),false);let v=cx.eval(&n);V::One(cx.cut(&v)).fault().map_or_else(||cx.cut(&v).plain(),|e|e.text().into())};assert_eq!(one("C1:C6*2","J3"),"40");assert_eq!(one("C1:C6*2","J9"),"#VALUE!");assert_eq!(one("SUMPRODUCT((B2:B6=\"North\")*C2:C6)","J9"),"95.5");assert_eq!(one("E1:E5","J4"),"7");}
#[test]fn every_function_is_known(){let w=world();let cx=Cx::new(&w,1,(9,9),true);for f in all(){if f.mask.starts_with('l'){continue;}for v in [V::One(Value::Num(1.0)),V::One(Value::text("1")),V::Area(vec![Place{sheet:1,r:Rect{r0:0,c0:4,r1:4,c1:4}}])]{let a:Vec<V>=(0..f.min.max(1)).map(|_|v.clone()).collect();let a=&a[..f.min as usize];if let V::One(Value::Err(Fault::Name))=run(&cx,f.name,a){panic!("{} is missing",f.name);}}}}

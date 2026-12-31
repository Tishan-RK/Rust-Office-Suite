use super::*;
fn at(s:&str)->At{read_cell(s).unwrap()}
fn ar(s:&str)->Rect{Rect::read(s).unwrap()}
fn typed(l:&[(&str,&str)])->Book{let mut b=Book::new();for (a,t) in l{b.enter(1,at(a),t).unwrap();}b.recalc(false);b}
fn row(b:&Book,r:&str)->String{let s=b.sheet(1).unwrap();ar(r).cells().map(|a|b.shown(s,a,255).text).collect::<Vec<_>>().join("|")}
fn src(b:&Book,a:&str)->String{b.input_text(1,at(a))}
#[test]fn filling(){
    let mut b=typed(&[("A1","1"),("A2","3"),("B1","Mon"),("C1","Item 9"),("D1","1/31/2024"),("D2","2/29/2024"),("E1","=A1*$B$9"),("F1","5"),("G1","x"),("H1","1st")]);
    b.act("Fill",|b|{b.fill(1,ar("A1:A2"),ar("A1:A5"),0)?;for c in ["B","C","E","F","G","H"]{b.fill(1,ar(&format!("{c}1")),ar(&format!("{c}1:{c}4")),0)?;}b.fill(1,ar("D1:D2"),ar("D1:D4"),0)}).unwrap();
    assert_eq!(row(&b,"A1:A5"),"1|3|5|7|9");assert_eq!(row(&b,"B1:B4"),"Mon|Tue|Wed|Thu");assert_eq!(row(&b,"C1:C4"),"Item 9|Item 10|Item 11|Item 12");assert_eq!(row(&b,"D3:D4"),"3/31/2024|4/30/2024");assert_eq!(src(&b,"E4"),"=A4*$B$9");assert_eq!((row(&b,"F1:F4"),row(&b,"G4:G4"),row(&b,"H1:H4")),("5|5|5|5".into(),"x".into(),"1st|2nd|3rd|4th".into()));
    b.act("Series",|b|b.fill(1,ar("F1"),ar("F1:F4"),2)).unwrap();assert_eq!(row(&b,"F1:F4"),"5|6|7|8");b.back(false);assert_eq!(row(&b,"F1:F4"),"5|5|5|5");b.back(false);assert_eq!(row(&b,"A3:A5"),"||");
}
#[test]fn sorting_and_filtering(){
    let mut b=typed(&[("A1","Name"),("B1","Sum"),("A2","Pear"),("B2","3"),("A3","apple"),("B3","10"),("A4","Fig"),("B4","7"),("C2","=B2*2"),("C3","=B3*2"),("C4","=B4*2"),("D1","=SUBTOTAL(9,B2:B4)")]);
    b.act("Sort",|b|b.sort(1,ar("A2:C4"),&[(0,false)])).unwrap();assert_eq!(row(&b,"A2:C4"),"apple|10|20|Fig|7|14|Pear|3|6");assert_eq!(src(&b,"C2"),"=B2*2");b.act("Sort",|b|b.sort(1,ar("A2:C4"),&[(1,true)])).unwrap();assert_eq!(row(&b,"B2:B4"),"10|7|3");
    b.act("Filter",|b|{b.sheet_mut(1).unwrap().filter=Filter{rect:Some(ar("A1:C4")),cols:vec![(1,Pass::Tests(vec![">5".into()],false))]};b.refilter(1);Ok(())}).unwrap();assert_eq!(b.sheet(1).unwrap().rows[&3].hidden,1);assert_eq!(row(&b,"D1"),"17");assert_eq!(b.choices_of(1,ar("A1:C4"),0).0,["apple","Fig","Pear"]);
    let c=b.copy(1,ar("A1:A4"),false).unwrap();b.act("Paste",|b|b.paste(&c,1,ar("F1"),Way::ALL)).unwrap();assert_eq!(row(&b,"F1:F4"),"Name|apple|Fig|");b.act("Clear",|b|{b.unhide_filtered(1,ar("A1:C4"));b.sheet_mut(1).unwrap().filter=Filter::default();Ok(())}).unwrap();assert_eq!(row(&b,"D1"),"20");
    b.enter(1,at("A3"),"apple").unwrap();b.enter(1,at("B3"),"10").unwrap();assert_eq!(b.act("Twice",|b|b.dedupe(1,ar("A2:B4"),&[0,1])).unwrap(),(1,2));assert_eq!(row(&b,"A2:B4"),"apple|10|Pear|3||");
    b.enter(1,at("H1"),"a,b,,c").unwrap();assert_eq!(b.divide(1,ar("H1"),",",true).unwrap(),3);assert_eq!(row(&b,"H1:J1"),"a|b|c");
}
#[test]fn pasting_and_moving(){
    let mut b=typed(&[("A1","1"),("A2","2"),("B1","=A1+1"),("B2","=A2+1"),("D1","=B1"),("D2","=SUM(B1:B2)")]);b.restyle(1,&[ar("A1:A2")],&|s,_,_|s.font.bold=true);let c=b.copy(1,ar("A1:B2"),false).unwrap();
    b.act("Paste",|b|b.paste(&c,1,ar("F5"),Way::ALL)).unwrap();assert_eq!((src(&b,"G6"),row(&b,"F5:G6")),("=F6+1".into(),"1|2|2|3".into()));assert!(b.style(b.sheet(1).unwrap().style_at(at("F5"))).font.bold);
    b.act("Paste",|b|b.paste(&c,1,ar("F10"),Way{what:2,flip:true,..Way::ALL})).unwrap();assert_eq!(row(&b,"F10:G11"),"1|2|2|3");assert_eq!(src(&b,"G11"),"3");b.act("Paste",|b|b.paste(&c,1,ar("F10"),Way{what:2,sum:1,flip:true,..Way::ALL})).unwrap();assert_eq!(row(&b,"F10:G11"),"2|4|4|6");b.act("Paste",|b|b.paste(&c,1,ar("F20"),Way{link:true,..Way::ALL})).unwrap();assert_eq!(src(&b,"G21"),"=B2");
    b.act("Paste",|b|b.paste(&c,1,ar("J1:M4"),Way::ALL)).unwrap();assert_eq!(row(&b,"L3:M4"),"1|2|2|3");
    b.act("Move",|b|b.carry(1,ar("B1:B2"),1,at("C5"))).unwrap();assert_eq!((src(&b,"C6"),src(&b,"D1"),src(&b,"D2"),row(&b,"D1:D2")),("=A2+1".into(),"=C5".into(),"=SUM(C5:C6)".into(),"2|5".into()));let two=b.add_sheet(1);b.act("Move",|b|b.carry(1,ar("C5:C6"),two,at("A1"))).unwrap();assert_eq!((src(&b,"D2"),b.input_text(two,at("A2"))),("=SUM(Sheet2!A1:A2)".into(),"=Sheet1!A2+1".into()));b.back(false);assert_eq!(src(&b,"D2"),"=SUM(C5:C6)");
    b.enter(1,at("P1"),"=SEQUENCE(3)").unwrap();b.recalc(false);b.act("Clear",|b|b.clear(1,&[ar("P1")],1)).unwrap();assert_eq!(row(&b,"P1:P3"),"||");
}
#[test]fn tables(){
    let mut b=typed(&[("A1","Item"),("B1","Sum"),("A2","a"),("B2","1"),("A3","b"),("B3","2"),("D1","=SUM(B2:B3)")]);let n=b.act("Table",|b|b.table_new(1,ar("A1:B3"),true,"TableStyleMedium2")).unwrap();b.enter(1,at("D1"),&format!("=SUM({n}[Sum])")).unwrap();b.recalc(false);assert_eq!(row(&b,"D1"),"3");
    b.act("Type",|b|{b.enter(1,at("A4"),"c")?;b.grow_tables(1,at("A4"));b.enter(1,at("B4"),"5")}).unwrap();assert_eq!((b.sheet(1).unwrap().tables[0].rect.name(),row(&b,"D1")),("A1:B4".into(),"8".into()));
    b.act("Type",|b|{b.enter(1,at("B1"),"Total")?;b.table_heads(1);Ok(())}).unwrap();assert_eq!(src(&b,"D1"),"=SUM(Table1[Total])");assert!(table_look(&b,&b.sheet(1).unwrap().tables[0],at("A1")).fill.is_some());b.act("Free",|b|b.table_free(1,1)).unwrap();assert_eq!((src(&b,"D1"),row(&b,"D1")),("=SUM($B$2:$B$4)".into(),"8".into()));assert!(b.style(b.sheet(1).unwrap().style_at(at("A1"))).font.bold);
}
#[test]fn conditions_and_checks(){
    let mut b=typed(&[("A1","1"),("A2","5"),("A3","9"),("A4","5"),("B1","x"),("B2","yes")]);let red=Touch{ink:Some(Ink::Rgb(0xff0000)),..Touch::default()};let rule=|t:Test,look:bool|Rule{areas:vec![ar("A1:A4")],test:t,look:look.then(||red.clone()),order:1,last:false,raw:String::new(),new:false};let stop=|k:&str|Stop{kind:k.into(),node:None};
    let hits=|b:&mut Book,t:Test|{b.sheet_mut(1).unwrap().rules=vec![rule(t,true)];let m=b.marks(1,ar("A1:C9"),&mut HashMap::new());let mut v:Vec<_>=m.iter().filter(|m|m.1.touch.ink.is_some()).map(|m|cell_name(*m.0)).collect();v.sort();v.join(" ")};
    assert_eq!(hits(&mut b,Test::Cell(4,vec![Node::Num(4.0)])),"A2 A3 A4");let n=parse("$B1=\"yes\"",&b).unwrap();assert_eq!(hits(&mut b,Test::Formula(n)),"A2");assert_eq!(hits(&mut b,Test::Twice(true)),"A2 A4");assert_eq!(hits(&mut b,Test::Top{n:1,percent:false,low:false}),"A3");assert_eq!(hits(&mut b,Test::Mean{above:false,equal:false,dev:0}),"A1");
    b.sheet_mut(1).unwrap().rules=vec![rule(Test::Scale(vec![(stop("min"),Ink::Rgb(0)),(stop("max"),Ink::Rgb(0xffffff))]),false),rule(Test::Bar{lo:stop("autoMin"),hi:stop("autoMax"),ink:Ink::Rgb(0xff),solid:false,only:false},false),rule(Test::Icons{set:"3Arrows".into(),at:[0.0,33.0,67.0].map(|v|(Stop{kind:"percent".into(),node:Some(Node::Num(v))},true)).to_vec(),back:false,only:true},false)];let m=b.marks(1,ar("A1:C9"),&mut HashMap::new());assert_eq!(m[&at("A2")].touch.fill.unwrap().ink,Ink::Rgb(0x808080));assert_eq!((m[&at("A3")].bar.unwrap().1,m[&at("A2")].icon.clone().unwrap().1,m[&at("A3")].icon.clone().unwrap().1,m[&at("A1")].bare),(1.0,1,2,true));
    b.sheet_mut(1).unwrap().valid=vec![Valid{areas:vec![ar("B1:B4")],kind:3,op:0,a:Some(Node::Text("yes,no".into())),b:None,blank:true,arrow:true,how:0,error:Some((String::new(),String::new())),hint:None,new:false},Valid{areas:vec![ar("A1:A4")],kind:1,op:0,a:Some(Node::Num(1.0)),b:Some(parse("B9",&b).unwrap()),blank:true,arrow:true,how:1,error:Some(("T".into(),"No".into())),hint:None,new:false}];b.enter(1,at("B9"),"6").unwrap();assert!(b.refuse(1,at("B1")).is_some()&&b.refuse(1,at("B2")).is_none()&&b.refuse(1,at("A1")).is_none());assert_eq!(b.refuse(1,at("A3")),Some((1,"T".into(),"No".into())));
}
#[test]fn sums_and_search(){
    let mut b=typed(&[("A1","1"),("A2","2"),("B1","3"),("B2","4"),("D5","Hello World"),("E5","=\"hel\"&\"lo\"")]);assert_eq!(b.autosum(1,ar("A3")),[(at("A3"),Some(ar("A1:A2")))]);assert_eq!(b.autosum(1,ar("A1:B3")),[(at("A3"),Some(ar("A1:A2"))),(at("B3"),Some(ar("B1:B2")))]);assert_eq!(b.autosum(1,ar("C1")),[(at("C1"),Some(ar("A1:B1")))]);let t=b.total(1,&[ar("A1:E5")]);assert_eq!((t.count,t.numbers,t.sum,t.high),(6,4,10.0,4.0));assert_eq!(b.region(1,at("A1")).name(),"A1:B2");
    let f=b.find((1,at("A1")),"hello",false,false,false,false,None).unwrap();assert_eq!(f.1,at("D5"));assert_eq!(b.find(f,"hello",false,false,false,false,None).unwrap().1,at("E5"));assert_eq!(b.find((1,at("E5")),"hello",false,false,false,false,None).unwrap().1,at("D5"));assert!(b.replace(1,at("D5"),"world","there",false,false).unwrap());assert_eq!(row(&b,"D5"),"Hello there");
    b.restyle(1,&[Rect{r0:0,r1:ROWS-1,c0:1,c1:1}],&|s,_,_|s.font.italic=true);let s=b.sheet(1).unwrap();assert!(b.style(s.style_at((900,1))).font.italic&&b.style(s.style_at((0,1))).font.italic&&!b.style(s.style_at((0,0))).font.italic);b.restyle(1,&[ar("A1:B2")],&|s,a,r|if a.0==r.r1{s.border.b=Edge{kind:4,ink:Ink::Auto};});let s=b.sheet(1).unwrap();assert_eq!((b.style(s.style_at((1,0))).border.b.kind,b.style(s.style_at((0,0))).border.b.kind),(4,0));
}

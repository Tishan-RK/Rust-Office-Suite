use super::*;
/// Every pivot table of a folder, worked out here from the copy of its list and compared with what the file shows.
#[test]fn same_as_in_the_files(){
    let Ok(dir)=std::env::var("OFFICE_PIVOTS") else{return};let (mut same,mut kept,mut off)=(0,0,0);let mut l:Vec<_>=std::fs::read_dir(dir).unwrap().flatten().map(|f|f.path()).collect();l.sort();
    for f in l{let n=f.file_name().unwrap().to_string_lossy().into_owned();let b=match crate::xlsx::open(&std::fs::read(&f).unwrap()){Ok(b)=>b,Err(e)=>{println!("{n}: {e}");continue}};
        for s in &b.sheets{for p in &s.pivots{if !p.why.is_empty(){kept+=1;println!("KEPT {n} {}: {}",p.name,p.why);continue;}let Some(r)=stored(&b.pack,p).filter(|r|!r.rows.is_empty()).or_else(||gather(&b,p).ok()) else{println!("NONE {n} {}",p.name);kept+=1;continue};
            let g=lay(p,&r).unwrap();let mut bad=vec![];let size=(p.rect.rows() as usize,p.rect.cols() as usize);if (g.cells.len(),g.cells[0].len())!=size{bad.push(format!("size {}x{} for {}x{}",g.cells.len(),g.cells[0].len(),size.0,size.1));}
            for (y,l) in g.cells.iter().enumerate(){for (x,c) in l.iter().enumerate(){let v=s.value((p.rect.r0+y as u32,p.rect.c0+x as u32));let same=match (&c.v,&v){(Value::Num(a),Value::Num(b))=>(a-b).abs()<=1e-6*(1.0+b.abs()),(a,b)=>a.plain()==b.plain()||a.plain().replace(" ","")==b.plain().replace(" ","")};if !same&&bad.len()<6{bad.push(format!("{}: {:?} for {:?}",cell_name((p.rect.r0+y as u32,p.rect.c0+x as u32)),c.v.plain(),v.plain()));}}}
            if bad.is_empty(){same+=1;}else{off+=1;println!("OFF {n} {} form {} rows {:?} cols {:?} data {}\n    {}",p.name,p.form,p.rows,p.cols,p.data.len(),bad.join("\n    "));}}}}
    println!("same {same} kept {kept} off {off}");
}
fn at(s:&str)->At{read_cell(s).unwrap()}
fn sheet(b:&Book,id:u32,r:&str)->Vec<String>{let r=Rect::read(r).unwrap();let s=b.sheet(id).unwrap();(r.r0..=r.r1).map(|y|(r.c0..=r.c1).map(|x|b.shown(s,(y,x),30).text.trim().to_owned()).collect::<Vec<_>>().join("|")).collect()}
fn again(b:&Book)->Book{let v=crate::xlsx_write::save(b).unwrap();if let Ok(d)=std::env::var("OFFICE_XDUMP"){static N:AtomicU64=AtomicU64::new(1);std::fs::write(format!("{d}/pivot{}.b.xlsx",N.fetch_add(1,Ordering::Relaxed)),&v).unwrap();}crate::xlsx::open(&v).unwrap()}
pub(crate) fn sales()->Book{let mut b=Book::new();let l=[["Date","Region","Product","Units","Price"],["2024-01-05","North","Tea","10","2.5"],["2024-02-11","South","Tea","4","2.5"],["2024-02-20","North","Coffee","7","4"],["2024-07-01","West","Coffee","3","4.5"],["2025-01-15","South","Milk","12","1"],["2025-03-03","North","Tea","6","2.75"]];for (y,r) in l.iter().enumerate(){for (x,t) in r.iter().enumerate(){b.enter(1,(y as u32,x as u32),t).unwrap();}}b.recalc_all();b}
pub(crate) fn plain(b:&Book)->Pivot{let mut p=Pivot{name:b.pivot_name(),rect:Rect::one(at("H1")),source:Source{sheet:Some(1),rect:Rect::read("A1:E7"),name:String::new()},..Pivot::default()};let r=gather(b,&p).unwrap();suit(&mut p,&r).unwrap();for f in &mut p.fields{f.sort=1;}p}
fn sum(f:usize,n:&str)->Data{Data{field:f,name:n.into(),how:0,show:0,num:String::new()}}
#[test]fn made_changed_and_kept(){
    let mut b=sales();let mut p=plain(&b);p.rows=vec![1];p.cols=vec![2];p.data=vec![sum(3,"Sum of Units")];b.act("Pivot",|b|b.pivot_fill(1,0,p.clone(),true)).unwrap();
    assert_eq!(sheet(&b,1,"H1:L6"),["Sum of Units|Column Labels|||","Row Labels|Coffee|Milk|Tea|Grand Total","North|7||16|23","South||12|4|16","West|3|||3","Grand Total|10|12|20|42"]);
    // Nothing else may write into it, and it cannot be torn.
    assert!(b.act("Type",|b|b.enter(1,at("I3"),"5")).unwrap_err().contains("pivot table"));assert!(b.act("Clear",|b|b.clear(1,&[Rect::read("I3:M9").unwrap()],1)).is_err());assert!(b.act("Row",|b|b.shift(1,&Shift{rows:true,at:2,n:1,only:None})).is_err());assert_eq!(sheet(&b,1,"I3:I3"),["7"]);
    // Rows above move it and its list.
    b.act("Row",|b|b.shift(1,&Shift{rows:true,at:0,n:2,only:None})).unwrap();let q=&b.sheet(1).unwrap().pivots[0];assert_eq!((q.rect.name(),q.source.rect.unwrap().name()),("H3:L8".into(),"A3:E9".into()));b.back(false);assert_eq!(b.sheet(1).unwrap().pivots[0].rect.name(),"H1:L6");
    // The list changes; the table follows when it is asked to.
    b.act("Type",|b|b.enter(1,at("D2"),"110")).unwrap();let q=b.sheet(1).unwrap().pivots[0].clone();b.act("Refresh",|b|b.pivot_fill(1,0,q,true)).unwrap();assert_eq!(sheet(&b,1,"L6:L6"),["142"]);
    let c=again(&b);assert_eq!(sheet(&c,1,"H1:L6"),sheet(&b,1,"H1:L6"));let q=c.sheet(1).unwrap().pivots[0].clone();assert_eq!((q.why.as_str(),&q.rows,&q.cols,q.form,q.data[0].name.as_str()),("",&vec![1],&vec![2],0,"Sum of Units"));
    // A second field below the first, filters, months and years, two values.
    let mut b=c;let mut p=q;p.rows=vec![1,2];p.cols=vec![];p.data.push(Data{how:2,num:"0.00".into(),..sum(4,"Average of Price")});b.act("Fields",|b|b.pivot_fill(1,0,p.clone(),true)).unwrap();
    assert_eq!(sheet(&b,1,"H1:J10"),["Row Labels|Sum of Units|Average of Price","North|123|3.08","Coffee|7|4.00","Tea|116|2.63","South|16|1.75","Milk|12|1.00","Tea|4|2.50","West|3|4.50","Coffee|3|4.50","Grand Total|142|2.88"]);let c=again(&b);assert_eq!(sheet(&c,1,"H1:J10"),sheet(&b,1,"H1:J10"));
    for form in [1,2]{let mut q=p.clone();q.form=form;q.tall=true;b.act("Form",|b|b.pivot_fill(1,0,q,false)).unwrap();let c=again(&b);assert_eq!(sheet(&c,1,"H1:L15"),sheet(&b,1,"H1:L15"));let mut c=c;let q=c.sheet(1).unwrap().pivots[0].clone();assert_eq!((q.form,q.why.clone()),(form,String::new()));let was=sheet(&c,1,"H1:L15");c.act("Again",|b|b.pivot_fill(1,0,q,true)).unwrap();assert_eq!(sheet(&c,1,"H1:L15"),was);if form==2{assert_eq!(was[1..5],["Region|Product|Sum of Units|Average of Price|","North|Coffee|7|4.00|","|Tea|116|2.63|","North Total||123|3.08|"]);}}
    let mut q=p.clone();q.form=0;let n=q.fields.len();let base=q.fields[0].clone();q.fields[0].group=Group::Date(3);q.fields.push(Field{name:"Years".into(),base:Some(0),group:Group::Date(1),num:String::new(),..base});q.rows=vec![n as i32,0];q.data.truncate(1);q.pages=vec![1];q.fields[1].hide=vec![Key::Text("West".into())];
    b.act("Group",|b|b.pivot_fill(1,0,q,true)).unwrap();assert_eq!(sheet(&b,1,"H1:I10"),["Region|(Multiple Items)","|","Row Labels|Sum of Units","2024|121","Jan|110","Feb|11","2025|18","Jan|12","Mar|6","Grand Total|139"]);
    let mut c=again(&b);assert_eq!(sheet(&c,1,"H1:I10"),sheet(&b,1,"H1:I10"));let q=c.sheet(1).unwrap().pivots[0].clone();assert_eq!((q.why.as_str(),q.fields[n].group,q.fields[0].group),("",Group::Date(1),Group::Date(3)));c.act("Again",|b|b.pivot_fill(1,0,q,true)).unwrap();assert_eq!(sheet(&c,1,"H1:I10"),sheet(&b,1,"H1:I10"));
    let d=behind(&c.sheet(1).unwrap().pivots[0],at("I6")).unwrap();assert_eq!(d.rows.len(),2);
    // Deleting it leaves the file without its parts.
    b.act("Delete",|b|b.pivot_drop(1,0)).unwrap();let c=again(&b);assert!(!c.pack.parts.keys().any(|k|k.contains("pivot")),"{:?}",c.pack.parts.keys());assert_eq!(sheet(&c,1,"H1:H4"),["","","",""]);
}
#[test]fn values_by_share_order_and_on_rows(){
    let mut b=sales();let mut p=plain(&b);p.rows=vec![2];p.data=vec![Data{show:1,..sum(3,"Share")}];p.fields[2].sort=2;p.fields[2].by=Some(0);b.act("Pivot",|b|b.pivot_fill(1,0,p.clone(),true)).unwrap();assert_eq!(sheet(&b,1,"H2:I5"),["Tea|47.62%","Milk|28.57%","Coffee|23.81%","Grand Total|100.00%"]);let c=again(&b);let q=&c.sheet(1).unwrap().pivots[0];assert_eq!((q.data[0].show,q.fields[2].sort,q.fields[2].by),(1,2,Some(0)));assert_eq!(sheet(&c,1,"H2:I5"),sheet(&b,1,"H2:I5"));
    p.data=vec![sum(3,"Units"),Data{how:3,..sum(4,"Top price")}];p.rows=vec![1,VALUES];p.fields[2].by=None;p.fields[2].sort=1;p.cols=vec![2];b.act("Rows",|b|b.pivot_fill(1,0,p.clone(),true)).unwrap();assert_eq!(sheet(&b,1,"H1:L7"),["|Column Labels|||","Row Labels|Coffee|Milk|Tea|Grand Total","North||||","Units|7||16|23","Top price|4||2.75|4","South||||","Units||12|4|16"]);let c=again(&b);assert_eq!(sheet(&c,1,"H1:L14"),sheet(&b,1,"H1:L14"));assert_eq!(c.sheet(1).unwrap().pivots[0].rows,vec![1,VALUES]);
    p.fields[3].group=Group::Step{from:0.0,to:12.0,by:5.0};p.rows=vec![3];p.cols=vec![];p.data=vec![Data{how:1,..sum(1,"Sales")}];b.act("Steps",|b|b.pivot_fill(1,0,p.clone(),true)).unwrap();assert_eq!(sheet(&b,1,"H1:I5"),["Row Labels|Sales","0-4|2","5-9|2","10-14|2","Grand Total|6"]);let mut c=again(&b);let q=c.sheet(1).unwrap().pivots[0].clone();c.act("Again",|b|b.pivot_fill(1,0,q,true)).unwrap();assert_eq!(sheet(&c,1,"H1:I5"),sheet(&b,1,"H1:I5"));
    // Something in the way is not overwritten.
    b.act("Type",|b|b.enter(1,at("H7"),"mine")).unwrap();p.rows=vec![1,2];assert!(b.act("Big",|b|b.pivot_fill(1,0,p,true)).unwrap_err().contains("cover H7"));assert_eq!(sheet(&b,1,"H7:H7"),["mine"]);
    // The sheet of the list gets another name, a copy of the sheet gets a table of its own.
    let mut c=again(&b);c.sheet_mut(1).unwrap().name="Sales 2".into();let new=c.copy_sheet(1,1).unwrap();let mut c=again(&c);assert_eq!(c.sheets.iter().map(|s|s.pivots.len()).collect::<Vec<_>>(),[1,1]);assert_ne!(c.sheets[0].pivots[0].name,c.sheets[1].pivots[0].name);let _=new;let id=c.sheets[0].id;let q=c.sheets[0].pivots[0].clone();assert_eq!(q.source.sheet,Some(id));c.act("Again",|b|b.pivot_fill(id,0,q,true)).unwrap();
}
/// Every table of a folder is worked out again, saved and read back.
#[test]fn files_after_a_refresh(){
    let Ok(dir)=std::env::var("OFFICE_PIVOTS") else{return};let mut n=0;let mut l:Vec<_>=std::fs::read_dir(dir).unwrap().flatten().map(|f|f.path()).collect();l.sort();
    for f in l{let name=f.file_name().unwrap().to_string_lossy().into_owned();let Ok(mut b)=crate::xlsx::open(&std::fs::read(&f).unwrap()) else{continue};let list:Vec<(u32,usize,Pivot)>=b.sheets.iter().flat_map(|s|s.pivots.iter().enumerate().map(|(i,p)|(s.id,i,p.clone())).collect::<Vec<_>>()).collect();let mut done=vec![];
        for (id,i,p) in list{if !p.why.is_empty(){continue;}match b.act("Refresh",|b|b.pivot_fill(id,i,p,true)){Ok(())=>done.push((id,i)),Err(e)=>println!("{name}: {e}")}}if done.is_empty(){continue;}n+=done.len();let c=again(&b);
        for (s,t) in b.sheets.iter().zip(&c.sheets){assert_eq!(s.pivots.len(),t.pivots.len(),"{name}");for (i,(p,q)) in s.pivots.iter().zip(&t.pivots).enumerate(){if !done.contains(&(s.id,i)){continue;}assert_eq!((q.why.as_str(),&p.rows,&p.cols,&p.pages,p.form,p.rect,&p.grand,p.heads),("",&q.rows,&q.cols,&q.pages,q.form,q.rect,&q.grand,q.heads),"{name}");let r=stored(&c.pack,q).unwrap();let (x,y)=(lay(p,p.records.as_ref().unwrap()).unwrap(),lay(q,&r).unwrap());for (a,b) in x.cells.iter().flatten().zip(y.cells.iter().flatten()){assert!(a.v.plain()==b.v.plain(),"{name}: {:?} {:?}",a.v,b.v);}}}}
    println!("refreshed {n}");
}

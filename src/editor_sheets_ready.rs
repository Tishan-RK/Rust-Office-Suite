//! Ready-made workbooks for the start page and small pictures of them.
use super::*;
use crate::book::{Edge,Fill,Style,Test,Rule,Stop,Valid};
pub(in crate::ui) const BOOKS:[&str;8]=["Empty workbook","Household budget","Invoice","Expense report","Loan","Task list","Weekly planner","Grade book"];
const MONEY:&str="#,##0.00";
struct Make{b:Book,id:u32}
impl Make{
    fn new(name:&str,wide:&[(u32,f64)])->Self{let mut b=Book::new();let id=b.now().id;b.now_mut().name=name.into();for (c,w) in wide{b.now_mut().change_column(*c,*c,&|k|k.width=Some(*w));}Self{b,id}}
    fn put(&mut self,at:&str,t:&str){let r=self.b.enter(self.id,read_cell(at).unwrap(),t);debug_assert!(r.is_ok(),"{at} {t} {r:?}");}
    /// Rows of texts from a cell on, divided by bars.
    fn rows(&mut self,at:&str,list:&[&str]){let a=read_cell(at).unwrap();for (y,l) in list.iter().enumerate(){for (x,t) in l.split('|').enumerate(){if !t.is_empty(){self.put(&cell_name((a.0+y as u32,a.1+x as u32)),t);}}}}
    fn look(&mut self,area:&str,f:&dyn Fn(&mut Style)){self.b.restyle(self.id,&[Rect::read(area).unwrap()],&|s,_,_|f(s));}
    fn title(&mut self,at:&str,t:&str){self.put(at,t);self.look(at,&|s|{s.font.size=440;s.font.bold=true;s.font.ink=Ink::Theme(4,-250);});self.high(read_cell(at).unwrap().0,33.0);}
    fn high(&mut self,r:u32,h:f32){let w=self.b.now_mut().row_mut(r);w.height=Some(h);w.custom=true;}
    fn head(&mut self,area:&str){self.look(area,&|s|{s.font.bold=true;s.font.ink=Ink::Theme(0,0);s.fill=Fill{kind:1,ink:Ink::Theme(4,0),back:Ink::Auto};s.v=1;});}
    fn sum(&mut self,area:&str){self.look(area,&|s|{s.font.bold=true;s.border.t=Edge{kind:4,ink:Ink::Theme(4,0)};s.border.b=Edge{kind:7,ink:Ink::Theme(4,0)};});}
    fn num(&mut self,area:&str,code:&str){self.look(area,&|s|s.num=code.into());}
    fn quiet(&mut self,area:&str){self.look(area,&|s|s.font.ink=Ink::Theme(1,450));}
    fn lines(&mut self,area:&str){self.look(area,&|s|{let e=Edge{kind:4,ink:Ink::Theme(0,-200)};s.border.l=e;s.border.r=e;s.border.t=e;s.border.b=e;});}
    fn table(&mut self,area:&str,look:&str){let r=self.b.table_new(self.id,Rect::read(area).unwrap(),true,look);debug_assert!(r.is_ok(),"{r:?}");}
    fn list(&mut self,area:&str,kind:u8,op:u8,a:Node,b:Option<Node>){self.b.now_mut().valid.push(Valid{areas:vec![Rect::read(area).unwrap()],kind,op,a:Some(a),b,blank:true,arrow:true,how:0,error:None,hint:None,new:false});}
    fn done(mut self)->Book{self.b.now_mut().cursor=(0,0);self.b.recalc_all();self.b.charts();self.b.undo.clear();self.b.redo.clear();self.b}
}
pub(super) fn build(n:usize)->Book{let today=number::plain(number::now().floor());match n{
    1=>{let mut m=Make::new("Budget",&[(0,28.0),(1,14.0),(2,14.0),(3,14.0),(4,3.0),(5,20.0),(6,14.0)]);m.title("A1","Household budget");m.put("A2","Replace the figures with your own. The totals follow.");m.quiet("A2");
        m.rows("A4",&["Income|Planned|Actual|Difference","Salary|3200|3200|=C5-B5","Other income|250|310|=C6-B6","Total income|=SUM(B5:B6)|=SUM(C5:C6)|=C7-B7"]);
        m.rows("A9",&["Expenses|Planned|Actual|Difference","Rent or mortgage|1100|1100|=B10-C10","Food|520|561.4|=B11-C11","Electricity, water, heating|180|172.25|=B12-C12","Transport|210|238.6|=B13-C13","Insurance|145|145|=B14-C14","Phone and internet|65|65|=B15-C15","Clothes|90|42.5|=B16-C16","Free time|160|205|=B17-C17","Savings|400|400|=B18-C18","Total expenses|=SUM(B10:B18)|=SUM(C10:C18)|=B19-C19"]);
        m.rows("F4",&["Summary|Amount","Income|=C7","Expenses|=C19","Left over|=G5-G6"]);for a in ["A4:D4","A9:D9","F4:G4"]{m.head(a);}for a in ["A7:D7","A19:D19","F7:G7"]{m.sum(a);}for a in ["B5:D7","B10:D19","G5:G7"]{m.num(a,"#,##0.00;[Red]-#,##0.00");}for a in ["B4:D4","B9:D9","G4"]{m.look(a,&|s|s.h=3);}m.done()},
    2=>{let mut m=Make::new("Invoice",&[(0,40.0),(1,11.0),(2,14.0),(3,16.0)]);m.title("A1","Invoice");m.rows("A3",&["Your company||Invoice number|1001","Street and number","Postcode and town","Phone and email"]);m.put("C4","Date");m.put("D4",&today);m.put("C5","To be paid by");m.put("D5","=D4+30");m.num("D4:D5",number::short_date());m.look("A3",&|s|s.font.bold=true);m.look("C3:C5",&|s|s.font.bold=true);m.look("D3:D5",&|s|s.h=3);
        m.rows("A8",&["For","Name of the customer","Street and number","Postcode and town"]);m.look("A8",&|s|{s.font.bold=true;s.font.ink=Ink::Theme(4,-250);});
        m.rows("A13",&["Description|Quantity|Price|Amount","First item|2|45","Second item|1|120","Third item|5|12.5"]);for r in 14..=23{m.put(&format!("D{r}"),&format!("=IF(B{r}=\"\",\"\",B{r}*C{r})"));}m.head("A13:D13");m.look("B13:D13",&|s|s.h=3);m.lines("A14:D23");m.num("C14:D23",MONEY);
        m.rows("C24",&["Sum|=SUM(D14:D23)","Tax rate|10%","Tax|=D24*D25","Total|=D24+D26"]);m.num("D24",MONEY);m.num("D26:D27",MONEY);m.sum("C27:D27");m.put("A29","Thank you for your order.");m.quiet("A29");m.b.now_mut().page.fit=Some((1,0));m.done()},
    3=>{let mut m=Make::new("Expenses",&[(0,13.0),(1,34.0),(2,18.0),(3,13.0),(4,13.0),(5,3.0),(6,18.0),(7,13.0)]);m.title("A1","Expense report");m.rows("A2",&["Name:","Period:"]);m.quiet("A2:A3");m.rows("A5",&["Date|What for|Kind|Amount|Paid"]);
        for (i,(t,k,v,p)) in [("Train to the customer","Travel",84.5,"Yes"),("Hotel, one night","Lodging",139.0,"Yes"),("Lunch with the customer","Meals",46.8,"No"),("Printer paper","Supplies",18.9,"No"),("Taxi","Travel",23.0,"No")].iter().enumerate(){let r=6+i;m.put(&format!("A{r}"),&number::plain(number::now().floor()-5.0+i as f64));m.rows(&format!("B{r}"),&[&format!("{t}|{k}|{v}|{p}")]);}
        m.table("A5:E10","TableStyleMedium2");m.num("A6:A10",number::short_date());m.num("D6:D10",MONEY);m.rows("G5",&["Kind|Sum","Travel","Lodging","Meals","Supplies","Total|=SUM(H6:H9)"]);for r in 6..=9{m.put(&format!("H{r}"),&format!("=SUMIFS(Table1[Amount],Table1[Kind],G{r})"));}m.head("G5:H5");m.sum("G10:H10");m.num("H6:H10",MONEY);m.look("H5",&|s|s.h=3);
        m.list("C6:C10",3,0,Node::Text("Travel,Lodging,Meals,Supplies".into()),None);m.list("E6:E10",3,0,Node::Text("Yes,No".into()),None);m.done()},
    4=>{let mut m=Make::new("Loan",&[(0,24.0),(1,15.0),(2,15.0),(3,15.0),(4,15.0)]);m.title("A1","Loan");m.rows("A3",&["Amount|20000","Interest in a year|4.5%","Years|5","Payment each month|=-PMT(B4/12,B5*12,B3)","Interest in all|=B6*B5*12-B3"]);m.look("A3:A7",&|s|s.font.bold=true);m.num("B3",MONEY);m.num("B4","0.00%");m.num("B6:B7",MONEY);m.look("B3:B5",&|s|{s.fill=Fill{kind:1,ink:Ink::Theme(7,800),back:Ink::Auto};});
        m.rows("A9",&["Month|Payment|Interest|Paid back|Left"]);m.head("A9:E9");m.look("B9:E9",&|s|s.h=3);for i in 0..360u32{let r=10+i;let left=if i==0{"$B$3".to_owned()}else{format!("E{}",r-1)};m.rows(&format!("A{r}"),&[&format!("=IF({}>$B$5*12,\"\",{})|=IF(A{r}=\"\",\"\",$B$6)|=IF(A{r}=\"\",\"\",{left}*$B$4/12)|=IF(A{r}=\"\",\"\",B{r}-C{r})|=IF(A{r}=\"\",\"\",MAX(0,{left}-D{r}))",i+1,i+1)]);}m.num("B10:E369",MONEY);m.look("A10:A369",&|s|s.h=1);m.b.now_mut().hold=(9,0);m.done()},
    5=>{let mut m=Make::new("Tasks",&[(0,38.0),(1,16.0),(2,13.0),(3,14.0),(4,12.0)]);m.title("A1","Task list");m.rows("A3",&["Task|Who|Due|State|Done","Collect the figures|||Done|100%","Write the first draft|||Busy|60%","Ask for opinions|||Waiting|0%","Correct and finish|||Waiting|0%"]);for r in 4..=7{m.put(&format!("C{r}"),&number::plain(number::now().floor()+(r as f64-4.0)*3.0));}
        m.table("A3:E7","TableStyleMedium6");m.num("C4:C7",number::short_date());m.num("E4:E7","0%");m.list("D4:D7",3,0,Node::Text("Waiting,Busy,Done".into()),None);let one=|k:&str,v:f64|Stop{kind:k.into(),node:Some(Node::Num(v))};let r=Rule{areas:vec![Rect::read("E4:E7").unwrap()],test:Test::Bar{lo:one("num",0.0),hi:one("num",1.0),ink:Ink::Rgb(0x7fb069),solid:true,only:false},look:None,order:1,last:false,raw:String::new(),new:true};m.b.now_mut().rules.push(r);m.done()},
    6=>{let mut m=Make::new("Week",&[(0,9.0),(1,17.0),(2,17.0),(3,17.0),(4,17.0),(5,17.0),(6,17.0),(7,17.0)]);m.title("A1","Weekly planner");m.put("A2","Week from");m.put("B2",&format!("={today}-WEEKDAY({today},2)+1"));m.num("B2",number::short_date());m.look("B2",&|s|s.h=1);for c in 1..8u32{m.put(&cell_name((3,c)),&format!("=$B$2+{}",c-1));}m.head("A4:H4");m.num("B4:H4","dddd d");m.look("B4:H4",&|s|s.h=2);for i in 0..13u32{m.put(&format!("A{}",5+i),&format!("{}:00",7+i));m.high(4+i,27.0);}m.high(3,22.0);m.num("A5:A17","h:mm");m.look("A5:A17",&|s|{s.v=0;s.font.ink=Ink::Theme(1,350);});m.lines("A5:H17");m.look("B5:H17",&|s|{s.wrap=true;s.v=0;});let g=&mut m.b.now_mut().page;g.landscape=true;g.fit=Some((1,1));m.done()},
    7=>{let mut m=Make::new("Grades",&[(0,24.0),(1,11.0),(2,11.0),(3,11.0),(4,11.0),(5,12.0),(6,9.0)]);m.title("A1","Grade book");m.rows("A3",&["Share|20%|20%|25%|35%","Student|Test 1|Test 2|Project|Exam|Points|Grade","Student 1|78|85|92|88","Student 2|65|71|80|69","Student 3|94|90|88|97","Student 4|52|60|74|58","Student 5|83|79|91|85"]);for r in 5..=9{m.put(&format!("F{r}"),&format!("=SUMPRODUCT($B$3:$E$3,B{r}:E{r})"));m.put(&format!("G{r}"),&format!("=IFS(F{r}>=90,\"A\",F{r}>=80,\"B\",F{r}>=70,\"C\",F{r}>=60,\"D\",TRUE,\"E\")"));}
        m.put("A10","Average");for c in ["B","C","D","E","F"]{m.put(&format!("{c}10"),&format!("=AVERAGE({c}5:{c}9)"));}m.head("A4:G4");m.look("B4:G4",&|s|s.h=2);m.look("B5:G10",&|s|s.h=2);m.look("B3:E3",&|s|s.h=2);m.quiet("A3:E3");m.lines("A5:G9");m.sum("A10:G10");m.num("F5:F9","0.0");m.num("B10:F10","0.0");m.list("B5:E9",2,0,Node::Num(0.0),Some(Node::Num(100.0)));m.done()},
    _=>Book::new()
}}
/// A small picture of a ready-made workbook, kept until the size changes.
pub(in crate::ui) unsafe fn cover(c:&Canvas,n:usize,x:i32,y:i32,w:i32,h:i32){unsafe{
    struct Shot(HBITMAP);impl Drop for Shot{fn drop(&mut self){unsafe{DeleteObject(self.0);}}}
    thread_local!{static KNOWN:std::cell::RefCell<HashMap<(usize,i32),Shot>>=std::cell::RefCell::default();}let (pw,ph)=(c.s(w),c.s(h));
    KNOWN.with(|k|{let mut k=k.borrow_mut();if k.len()>60{k.clear();}let shot=k.entry((n,pw)).or_insert_with(||{
        let b=build(n);let s=b.now();let all=if n==0{420.0}else{Lens{s,k:1.0}.cols(0,s.used().c1+1) as f32+16.0};let z=pw as f32/all;let lens=Lens{s,k:z};
        let mem=CreateCompatibleDC(c.dc);let bmp=CreateCompatibleBitmap(c.dc,pw,ph);let old=SelectObject(mem,bmp);PatBlt(mem,0,0,pw,ph,WHITENESS);let edge=(8.0*z) as i32;let (at,end)=if n==0{(0,pw)}else{(edge,pw)};
        let (rows,cols)=(lens.row_slots(0,ROWS-1,at,ph),lens.col_slots(0,COLS-1,at,end));view::cells(mem,&b,s,&rows,&cols,&Ways{k:z,grid:Some(if n==0{0xd3d7dd}else{0xe6e8ec}),fine:false,skip:None,marks:&b.marks(b.now().id,Rect{r0:0,c0:0,r1:60,c1:12},&mut HashMap::new()),formulas:false});SelectObject(mem,old);DeleteDC(mem);Shot(bmp)});
        let mem=CreateCompatibleDC(c.dc);let old=SelectObject(mem,shot.0);BitBlt(c.dc,c.s(x),c.s(y),pw,ph,mem,0,0,SRCCOPY);SelectObject(mem,old);DeleteDC(mem);});
}}

//! Tests of the spreadsheet window: commands run as from the ribbon, with prepared answers for menus and dialogs.
use super::*;use crate::book::{Pass,Test};use tools::Sh::{self as T};use pick::{Answer,REPLY};
unsafe fn window(n:usize)->(HWND,*mut State){unsafe{SetKeyboardState([0u8;256].as_ptr());dropdown::CHOICES.with(|c|*c.borrow_mut()=Some(Default::default()));forms::WORDS.with(|c|*c.borrow_mut()=Some(Default::default()));let h=create(null_mut(),false,None,false);let p=tabs::state(h);MoveWindow(h,0,0,1300,860,0);blank_book(&mut *p,n).unwrap();super::super::layout(h,&mut *p);(h,p)}}
unsafe fn done(h:HWND,p:*mut State){unsafe{(*p).dirty=false;DestroyWindow(h);dropdown::CHOICES.with(|c|*c.borrow_mut()=None);forms::WORDS.with(|c|*c.borrow_mut()=None);}}
fn choose_next(v:&[usize]){dropdown::CHOICES.with(|c|c.borrow_mut().as_mut().unwrap().extend(v));}
fn words(v:&[Option<&str>]){forms::WORDS.with(|c|c.borrow_mut().as_mut().unwrap().push_back(v.iter().map(|t|t.map(str::to_owned)).collect()));}
fn left(){assert_eq!(dropdown::CHOICES.with(|c|c.borrow().as_ref().unwrap().len()),0,"menus not asked for");assert_eq!(forms::WORDS.with(|c|c.borrow().as_ref().unwrap().len()),0,"dialogs not asked for");assert!(REPLY.with(|r|r.borrow().is_empty()),"lists not asked for");}
unsafe fn on(h:HWND,p:*mut State,a:&str){unsafe{choose_area(h,&mut *p,Rect::read(a).unwrap());}}
/// Run a command and give back what the status line says.
unsafe fn sh(h:HWND,p:*mut State,c:T)->String{unsafe{(*p).status.clear();command(h,p,Cmd::Sh(c));left();(*p).status.clone()}}
unsafe fn put_in(h:HWND,p:*mut State,a:&str,t:&str)->bool{unsafe{on(h,p,a);begin(h,&mut *p,Some(t),true);commit(h,p,false,false)}}
/// Rows of texts divided by bars, from a cell on.
unsafe fn rows(h:HWND,p:*mut State,a:&str,v:&[&str]){unsafe{let at=read_cell(a).unwrap();for (y,l) in v.iter().enumerate(){for (x,t) in l.split('|').enumerate(){if !t.is_empty(){assert!(put_in(h,p,&cell_name((at.0+y as u32,at.1+x as u32)),t));}}}}}
unsafe fn seen(p:*mut State,a:&str)->String{unsafe{let d=desk(&mut *p);let s=d.b.now().clone();d.b.shown(&s,read_cell(a).unwrap(),60).text}}
unsafe fn text(p:*mut State,a:&str)->String{unsafe{let d=desk(&mut *p);d.b.input_text(d.id(),read_cell(a).unwrap())}}
unsafe fn look(p:*mut State,a:&str)->crate::book::Style{unsafe{let d=desk(&mut *p);(**d.b.style(d.b.now().style_at(read_cell(a).unwrap()))).clone()}}
unsafe fn sheet<'a>(p:*mut State)->&'a Sheet{unsafe{desk(&mut *p).b.now()}}
/// Written out and read again.
unsafe fn again(p:*mut State)->Book{unsafe{let b=output(&mut *p,"xlsx").unwrap();if let Some(o)=std::env::var_os("OFFICE_XDUMP"){thread_local!{static N:std::cell::Cell<u32> =const{std::cell::Cell::new(0)};}let n=N.with(|n|{n.set(n.get()+1);n.get()});fs::write(PathBuf::from(o).join(format!("ui{:?}-{n}.b.xlsx",std::thread::current().name().unwrap_or("x").rsplit(':').next().unwrap()).replace('"',"")),&b).unwrap();}xlsx::open(&b).unwrap()}}
#[test]fn cells_are_typed_changed_and_undone(){unsafe{
    let (h,p)=window(0);let s=&mut *p;assert!(s.book.is_some()&&!s.dirty&&tabs::title(h).starts_with("Workbook"),"{}",tabs::title(h));
    rows(h,p,"A1",&["Item|Price|Pieces|Sum","Pen|1.5|4|=B2*C2","Book|12|2|=B3*C3"]);assert!(put_in(h,p,"D4","=SUM(D2:D3"));assert_eq!((seen(p,"D4").as_str(),text(p,"D4").as_str()),("30","=SUM(D2:D3)"),"a missing bracket is added");assert!(s.dirty);
    put_in(h,p,"B2","2.5");assert_eq!(seen(p,"D4"),"34");command(h,p,Cmd::Undo);assert_eq!(seen(p,"D4"),"30");command(h,p,Cmd::Redo);assert_eq!(seen(p,"D4"),"34");
    on(h,p,"D2:D3");let (place,sums)=standing(s);assert_eq!(place,"Sheet 1 of 1");assert!(sums.starts_with("Sum: 34   Average: 17   Count: 2"),"{sums}");
    // Escape keeps the old text; typing goes to the right cell.
    on(h,p,"A2");begin(h,s,Some("X"),true);assert!(desk(s).typing.is_some());assert_eq!(keys(s),Some(desk(s).cell));SendMessageW(desk(s).cell,WM_KEYDOWN,VK_ESCAPE as usize,1);assert!(desk(s).typing.is_none());assert_eq!(seen(p,"A2"),"Pen");
    // Through the window, as the keyboard does it.
    on(h,p,"F1");let g=desk(s).grid;for c in "=1+2".encode_utf16(){let to=keys(s).unwrap();SendMessageW(to,WM_CHAR,c as usize,1);}assert_eq!(read(desk(s).cell),"=1+2");SendMessageW(desk(s).cell,WM_KEYDOWN,VK_RETURN as usize,1);assert_eq!(seen(p,"F1"),"3");assert_eq!(desk(s).at(),(1,5));
    on(h,p,"A1:D1");SendMessageW(g,WM_KEYDOWN,VK_DELETE as usize,1);assert_eq!(seen(p,"A1"),"");command(h,p,Cmd::Undo);assert_eq!(seen(p,"A1"),"Item");
    SendMessageW(g,WM_KEYDOWN,VK_HOME as usize,1);SendMessageW(g,WM_KEYDOWN,VK_DOWN as usize,1);SendMessageW(g,WM_KEYDOWN,VK_RIGHT as usize,1);assert_eq!(desk(s).at(),(1,1));
    // One formula for a whole range, and a range that fills itself.
    on(h,p,"H1:H3");begin(h,s,Some("=B2:B3*2"),true);assert!(commit(h,p,false,true));assert_eq!((seen(p,"H1").as_str(),seen(p,"H2").as_str(),seen(p,"H3").as_str()),("5","24","#N/A"));put_in(h,p,"J1","=SEQUENCE(3)");assert_eq!(seen(p,"J3"),"3");
    let b=again(p);assert_eq!(b.input_text(b.now().id,(3,3)),"=SUM(D2:D3)");assert_eq!(b.fixed_array(b.now().id,(1,7)).map(|r|r.name()),Some("H1:H3".into()));done(h,p);
}}
#[test]fn cells_get_their_looks(){unsafe{
    let (h,p)=window(0);rows(h,p,"A1",&["1234.5|0.25|long text that goes on and on"]);on(h,p,"A1:B1");
    for c in [Cmd::Bold,Cmd::Italic,Cmd::Underline,Cmd::Center]{command(h,p,c);}let l=look(p,"B1");assert!(l.font.bold&&l.font.italic&&l.font.under==1&&l.h==2);command(h,p,Cmd::Bold);assert!(!look(p,"A1").font.bold);
    on(h,p,"A1");sh(h,p,T::Num(1));assert_eq!(seen(p,"A1"),"1,234.50");sh(h,p,T::More);assert_eq!(seen(p,"A1"),"1,234.500");sh(h,p,T::Fewer);sh(h,p,T::Fewer);assert_eq!(seen(p,"A1"),"1,234.5");on(h,p,"B1");sh(h,p,T::Num(5));assert_eq!(seen(p,"B1"),"25%");
    on(h,p,"A1:B2");for n in 0..12{choose_next(&[n]);sh(h,p,T::Borders);}choose_next(&[1]);sh(h,p,T::Borders);let (a,b)=(look(p,"A1").border,look(p,"B2").border);assert!(a.l.kind>0&&a.t.kind>0&&a.r.kind==0&&b.r.kind>0&&b.b.kind>0&&b.l.kind==0,"{a:?} {b:?}");
    on(h,p,"C1");sh(h,p,T::Wrap);assert!(look(p,"C1").wrap&&sheet(p).row_px(0)>30.0,"{}",sheet(p).row_px(0));sh(h,p,T::Up(1));assert_eq!(look(p,"C1").v,1);for n in 0..6{choose_next(&[n]);sh(h,p,T::Turn);}assert_eq!(look(p,"C1").turn,255);choose_next(&[6]);words(&[Some("45")]);sh(h,p,T::Turn);assert_eq!(look(p,"C1").turn,45);
    on(h,p,"A4:C5");put_in(h,p,"A4","Title");on(h,p,"A4:C5");choose_next(&[0]);sh(h,p,T::Merge);assert_eq!(sheet(p).merges.iter().map(|m|m.name()).collect::<Vec<_>>(),["A4:C5"]);on(h,p,"B5");assert_eq!(desk(&mut *p).at(),(3,0));choose_next(&[3]);sh(h,p,T::Merge);assert!(sheet(p).merges.is_empty());
    on(h,p,"A1");words(&[Some("30")]);choose_next(&[0]);sh(h,p,T::Size);assert!((sheet(p).col_px(0)-215.0).abs()<2.0,"{}",sheet(p).col_px(0));choose_next(&[1]);words(&[Some("40")]);sh(h,p,T::Size);assert_eq!(sheet(p).row_px(0),53.0);choose_next(&[2]);sh(h,p,T::Size);assert!(sheet(p).col_px(0)<90.0);
    on(h,p,"A7:A8");sh(h,p,T::Hide(true));assert_eq!(sheet(p).row_px(6),0.0);on(h,p,"A6:A9");sh(h,p,T::Show(true));assert!(sheet(p).row_px(6)>0.0);
    on(h,p,"D1");choose_next(&[3]);let t=sh(h,p,T::Looks);assert!(look(p,"D1").fill.kind>0||look(p,"D1").font!=look(p,"E1").font||look(p,"D1").named>0,"{t}");
    on(h,p,"A1");command(h,p,Cmd::Painter);let q=&mut *p;assert!(desk(q).brush.is_some());let b=again(p);let s=b.now();assert_eq!((&*b.style(s.style_at((0,1))).num,b.style(s.style_at((0,2))).turn),("0%",45));done(h,p);
}}
#[test]fn lists_are_summed_up_on_a_new_sheet(){unsafe{
    let (h,p)=window(0);rows(h,p,"A1",&["Town|Month [x]|Sales","Rome|2|10","Oslo|1|5","Rome|1|7","Oslo|2|1.5","Rome|2|3"]);let ask=|v:&[usize]|REPLY.with(|r|*r.borrow_mut()=v.iter().rev().map(|i|if *i==99{Answer::Action(0)}else{Answer::Row(*i)}).collect());
    on(h,p,"B3");ask(&[0,0,0,1]);let t=sh(h,p,T::Summary);assert!(t.contains("follows"),"{t}");assert_eq!(sheet(p).name,"Summary");let row=move|a:[&str;4]|a.map(move|a|seen(p,a));
    assert_eq!(row(["A1","B3","C3","D3"]),["Sum of Sales by Town and Month [x]","Total","1","2"]);assert_eq!(row(["A4","B4","C4","D4"]),["Total","26.5","12","14.5"]);assert_eq!(row(["A5","B5","C5","D5"]),["Oslo","6.5","5","1.5"]);assert_eq!(row(["A6","B6","C6","D6"]),["Rome","20","7","13"]);assert!(look(p,"C3").font.bold&&sheet(p).col_px(0)<250.0&&sheet(p).row_px(0)>26.0);assert_eq!(text(p,"A1"),"Sum of Sales by Town and Month [x]");
    // The numbers are formulas, so a change in the list shows at once, also in a file.
    let first=desk(&mut *p).b.sheets[0].id;let b=&mut desk(&mut *p).b;b.act("x",|b|b.enter(first,(1,0),"Bari")).unwrap();assert_eq!(row(["A5","B5","A7","B7"]),["Bari","10","Rome","10"]);let b=again(p);let s=b.now();assert_eq!(b.shown(s,(4,1),20).text,"10");assert!(b.input_text(s.id,(4,2)).starts_with("=SUMIFS("));
    // The other ways, and a table that grows.
    show_sheet(h,&mut *p,first);on(h,p,"A1");words(&[None,None]);sh(h,p,T::Table);on(h,p,"A2");ask(&[0,99,1]);sh(h,p,T::Summary);assert_eq!(sheet(p).name,"Summary 2");assert_eq!(row(["A1","B4","A6","B6"]),["Number of rows by Town","5","Oslo","2"]);
    let b=&mut desk(&mut *p).b;b.act("x",|b|{for (c,t) in ["Oslo","9","100"].iter().enumerate(){b.enter(first,(6,c as u32),t)?;b.grow_tables(first,(6,c as u32));}Ok(())}).unwrap();assert_eq!(seen(p,"B4"),"6");
    for (way,want) in [(2,"37.75"),(3,"100"),(4,"1.5")]{show_sheet(h,&mut *p,first);on(h,p,"A2");ask(&[0,0,way,1]);let t=sh(h,p,T::Summary);assert_eq!((seen(p,"A6"),seen(p,"B6").chars().take(5).collect::<String>()),("Oslo".into(),if way==2{"35.5".into()}else{want.to_owned()}),"{t}");}
    show_sheet(h,&mut *p,first);rows(h,p,"H1",&["Word","a","b"]);on(h,p,"H2");ask(&[0,0]);assert!(sh(h,p,T::Summary).contains("No column"));done(h,p);
}}
#[test]fn rows_are_moved_filled_sorted_and_split(){unsafe{
    let (h,p)=window(0);rows(h,p,"A1",&["Name|Points","Bo|7","Al|12","Cy|3","Al|12"]);put_in(h,p,"D1","=SUM(B2:B5)");
    on(h,p,"A3");choose_next(&[1]);let t=sh(h,p,T::Insert);assert_eq!((seen(p,"A4").as_str(),text(p,"D1").as_str()),("Al","=SUM(B2:B6)"),"{t}");command(h,p,Cmd::Undo);assert_eq!(text(p,"D1"),"=SUM(B2:B5)");
    on(h,p,"B2");sh(h,p,T::SortDown);assert_eq!(["B2","B3","B4","B5"].map(|a|seen(p,a)),["12","12","7","3"]);on(h,p,"A2");sh(h,p,T::Sort);assert_eq!(seen(p,"A2"),"Al");assert_eq!(seen(p,"A1"),"Name","the heading stays");
    on(h,p,"A2");REPLY.with(|r|r.borrow_mut().push(Answer::Ticks(vec![true,true])));let t=sh(h,p,T::Dedupe);assert!(t.starts_with("1 duplicate"),"{t}");assert_eq!(seen(p,"A5"),"");
    put_in(h,p,"F1","1");put_in(h,p,"F2","3");on(h,p,"F1:F2");let d=desk(&mut *p);let id=d.id();run(h,p,"Fill",|b,_,_|b.fill(id,Rect::read("F1:F2").unwrap(),Rect::read("F1:F5").unwrap(),0));assert_eq!(seen(p,"F5"),"9");
    put_in(h,p,"H1","=F1*2");on(h,p,"H1:H5");sh(h,p,T::FillTo(0));assert_eq!((text(p,"H5").as_str(),seen(p,"H5").as_str()),("=F5*2","18"));on(h,p,"F6");choose_next(&[0]);sh(h,p,T::Sums);assert!(commit(h,p,false,false));assert_eq!(text(p,"F6"),"=SUM(F1:F5)");
    rows(h,p,"K1",&["a,b;c","d,e;f"]);on(h,p,"K1:K2");words(&[None,Some("1")]);let t=sh(h,p,T::Divide);assert_eq!((seen(p,"L1").as_str(),seen(p,"M2").as_str()),("b","f"),"{t}");
    put_in(h,p,"K5","  two   words ");on(h,p,"K5");choose_next(&[0]);sh(h,p,T::Tidy);assert_eq!(seen(p,"K5"),"two words");choose_next(&[1]);sh(h,p,T::Tidy);assert_eq!(seen(p,"K5"),"TWO WORDS");
    // Copied with formats and formulas, pasted as values.
    on(h,p,"H1:H2");command(h,p,Cmd::Copy);assert!(desk(&mut *p).ants.is_some());on(h,p,"P1");command(h,p,Cmd::PasteText);assert_eq!(text(p,"P2"),"=N2*2");on(h,p,"Q1");choose_next(&[0]);sh(h,p,T::PasteAs);assert_eq!(text(p,"Q2"),"6");
    on(h,p,"H1");command(h,p,Cmd::Cut);on(h,p,"R9");command(h,p,Cmd::PasteText);assert_eq!((text(p,"R9").as_str(),text(p,"H1").as_str()),("=F1*2",""));
    on(h,p,"A1:B4");choose_next(&[1]);sh(h,p,T::ClearMenu);assert_eq!(seen(p,"B3"),"");
    // The hidden parts of an outline.
    on(h,p,"A10:A12");choose_next(&[0]);sh(h,p,T::Group(true));assert_eq!(sheet(p).rows[&10].level,1);on(h,p,"A11");sh(h,p,T::Fold);assert_eq!(sheet(p).row_px(10),0.0);let b=again(p);assert!(b.now().rows[&10].level==1&&b.now().row_px(10)==0.0);done(h,p);
}}
#[test]fn tables_filters_and_checks_work_from_the_ribbon(){unsafe{
    let (h,p)=window(0);rows(h,p,"A1",&["Town|People","Bern|134","Ulm|126","Graz|292","Linz|207"]);on(h,p,"B3");words(&[]);let t=sh(h,p,T::Table);assert!(table_here(&*p).is_some(),"{t}");assert_eq!((*p).tab,17);assert_eq!(sheet(p).tables[0].rect.name(),"A1:B5");
    sh(h,p,T::TableTotal);assert_eq!(seen(p,"B6"),"759","{}",text(p,"B6"));sh(h,p,T::TableBands);assert_eq!(sheet(p).tables[0].flags&1,0);words(&[Some("Towns")]);sh(h,p,T::TableName);put_in(h,p,"D1","=MAX(Towns[People])");assert_eq!(seen(p,"D1"),"292");on(h,p,"B2");REPLY.with(|r|r.borrow_mut().push(Answer::Row(5)));sh(h,p,T::TableLook);
    // Only big towns, by a condition.
    {let b=&mut desk(&mut *p).b;let id=b.now().id;b.sheet_mut(id).unwrap().tables[0].criteria=vec![(1,Pass::Tests(vec![">200".into()],true))];b.refilter(id);}sh(h,p,T::Refilter);assert!(sheet(p).row_px(1)==0.0&&sheet(p).row_px(3)>0.0);assert_eq!(seen(p,"B6"),"499");sh(h,p,T::Clean);assert!(sheet(p).row_px(1)>0.0);assert_eq!(seen(p,"B6"),"759");
    // Conditions of every kind.
    on(h,p,"B2:B5");choose_next(&[0,0,0]);words(&[Some("200")]);let t=sh(h,p,T::Rules);assert_eq!(sheet(p).rules.len(),1,"{t}");assert!(matches!(&sheet(p).rules[0].test,Test::Cell(4,_)));choose_next(&[3,1]);sh(h,p,T::Rules);choose_next(&[4,0]);sh(h,p,T::Rules);choose_next(&[5,1]);sh(h,p,T::Rules);assert_eq!(sheet(p).rules.len(),4);
    let id=desk(&mut *p).id();let m=desk(&mut *p).b.marks(id,Rect::read("A1:C9").unwrap(),&mut HashMap::new());assert!(m.contains_key(&(3,1)));
    // A list to choose from refuses other entries.
    on(h,p,"F1");choose_next(&[0]);words(&[Some("red,green")]);let t=sh(h,p,T::Check);assert_eq!(sheet(p).valid.len(),1,"{t}");assert_eq!(sheet(p).valid[0].kind,3);let b=&mut desk(&mut *p).b;b.enter(id,(0,5),"blue").unwrap();assert!(b.refuse(id,(0,5)).is_some());b.enter(id,(0,5),"red").unwrap();assert!(b.refuse(id,(0,5)).is_none());on(h,p,"F1");choose_next(&[1]);sh(h,p,T::List);assert_eq!(seen(p,"F1"),"green");
    let b=again(p);let s=b.now();assert_eq!((s.tables[0].name.as_str(),s.rules.len(),s.valid.len()),("Towns",4,1));on(h,p,"A1");sh(h,p,T::TableFree);assert!(sheet(p).tables.is_empty());assert_eq!(text(p,"D1"),"=MAX($B$2:$B$5)");done(h,p);
}}
#[test]fn names_notes_links_and_protection(){unsafe{
    let (h,p)=window(0);rows(h,p,"A1",&["2","3","=A1*A2+4"]);on(h,p,"A1:A2");words(&[Some("Both")]);let t=sh(h,p,T::NameNew);put_in(h,p,"B1","=SUM(Both)");assert_eq!(seen(p,"B1"),"5","{t}");on(h,p,"D4");words(&[Some("Both")]);command(h,p,Cmd::GoTo);assert_eq!(desk(&mut *p).area().name(),"A1:A2");
    on(h,p,"A3");words(&[None,Some("25"),Some("A1")]);let t=sh(h,p,T::Goal);assert_eq!(seen(p,"A3"),"25","{t}");assert_eq!(seen(p,"A1"),"7");sh(h,p,T::Sources);assert_eq!(desk(&mut *p).at(),(0,0),"what a formula uses is selected");
    on(h,p,"C2");words(&[Some("Look here")]);sh(h,p,T::Note);on(h,p,"A1");sh(h,p,T::NoteNext);assert_eq!(desk(&mut *p).at(),(1,2));sh(h,p,T::NoteDelete);assert!(sheet(p).notes.is_empty());command(h,p,Cmd::Undo);assert_eq!(sheet(p).notes.len(),1);
    on(h,p,"C3");words(&[Some("Site"),Some("https://example.com")]);command(h,p,Cmd::Link);assert_eq!((seen(p,"C3").as_str(),sheet(p).links.len()),("Site",1),"{}",(*p).status);
    choose_next(&[0]);let t=sh(h,p,T::Protect);assert!(sheet(p).guard.is_some(),"{t}");let had=text(p,"A1");on(h,p,"A1");begin(h,&mut *p,Some("9"),true);assert!(desk(&mut *p).typing.is_none(),"a protected cell takes no text");assert_eq!(text(p,"A1"),had);command(h,p,Cmd::Bold);assert!(!look(p,"A1").font.bold);let b=again(p);assert!(b.now().guard.is_some()&&b.now().notes.len()==1&&b.now().links.len()==1);sh(h,p,T::Protect);assert!(sheet(p).guard.is_none());
    on(h,p,"C1");REPLY.with(|r|r.borrow_mut().push(Answer::Row(0)));words(&[Some("A1:A2")]);let t=sh(h,p,T::Fn(0));assert!(text(p,"C1").starts_with('=')||desk(&mut *p).typing.is_some()||!t.is_empty(),"{t}");done(h,p);
}}
#[test]fn sheets_pages_and_files(){unsafe{
    let (h,p)=window(0);let s=&mut *p;rows(h,p,"A1",&["1","2"]);sh(h,p,T::SheetNew);assert_eq!(standing(s).0,"Sheet 2 of 2");put_in(h,p,"A1","=SUM(Sheet1!A1:A2)");assert_eq!(seen(p,"A1"),"3");words(&[Some("Result")]);sh(h,p,T::SheetName);assert_eq!(sheet(p).name,"Result");sh(h,p,T::SheetCopy);assert_eq!(desk(s).b.sheets.len(),3);sh(h,p,T::SheetHide);assert_eq!(standing(s).0.split(' ').next_back(),Some("2"));choose_next(&[0]);sh(h,p,T::SheetShow);assert_eq!(desk(s).b.sheets.iter().filter(|s|s.state==0).count(),3);sh(h,p,T::SheetMove(-1));
    let first=desk(s).b.sheets[0].id;show_sheet(h,s,first);choose_next(&[1]);sh(h,p,T::Turned);assert!(sheet(p).page.landscape);choose_next(&[2]);sh(h,p,T::Margins);choose_next(&[1]);sh(h,p,T::Fit);assert_eq!(sheet(p).page.fit,Some((1,1)));on(h,p,"A1");choose_next(&[0]);sh(h,p,T::Titles);on(h,p,"A1:B9");choose_next(&[0]);sh(h,p,T::Area);on(h,p,"A5");choose_next(&[0]);sh(h,p,T::Breaks);assert_eq!(sheet(p).page.rows.len(),1);words(&[Some("Left"),Some("&A"),None,None,Some("&P of &N")]);let t=sh(h,p,T::Parts);assert!(sheet(p).page.footer.contains("&P"),"{t}");
    choose_next(&[1]);sh(h,p,T::Hold);assert_eq!(sheet(p).hold,(1,0));for c in [T::Grid,T::Heads,T::Zeros,T::PrintGrid,T::PrintHeads]{sh(h,p,c);}assert!(!sheet(p).grid&&!sheet(p).heads&&sheet(p).page.grid);sh(h,p,T::Heads);sh(h,p,T::Preview);assert!(desk(s).preview.is_some());command(h,p,Cmd::NextPage);sh(h,p,T::Preview);assert!(desk(s).preview.is_none());sh(h,p,T::Formulas);assert!(desk(s).formulas);sh(h,p,T::Formulas);let t=sh(h,p,T::Calc);assert!(t.contains("worked out"),"{t}");sh(h,p,T::ByHand);sh(h,p,T::ByHand);
    let pdf=pdf_bytes_of(s);assert!(pdf.starts_with(b"%PDF"));assert!(first_page(s).unwrap().starts_with(&[0x89,b'P',b'N',b'G']));assert_eq!(String::from_utf8(output(s,"csv").unwrap()).unwrap().trim_start_matches('\u{feff}').split_whitespace().collect::<Vec<_>>(),["1","2"]);
    let b=again(p);assert_eq!(b.sheets.len(),3);let k=b.sheets.iter().find(|s|s.name=="Sheet1").unwrap();assert!(k.page.landscape&&k.page.fit==Some((1,1))&&k.page.rows.len()==1&&k.hold==(1,0));assert!(b.names.iter().any(|n|n.name=="_xlnm.Print_Titles")&&b.names.iter().any(|n|n.name=="_xlnm.Print_Area"));
    // A saved file opens again, and a new document leaves nothing of the workbook behind.
    let dir=std::env::temp_dir().join(format!("ro-sheet-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();let f=dir.join("a.xlsx");fs::write(&f,output(s,"xlsx").unwrap()).unwrap();open(s,&f).unwrap();assert!(!s.dirty);assert_eq!(s.path.as_deref(),Some(f.as_path()));assert!(s.protected.is_some(),"an opened file is kept safe");s.protected=None;put_in(h,p,"C1","kept");assert!(super::super::save(h,p,false),"{}",s.status);let again=xlsx::open(&fs::read(&f).unwrap()).unwrap();assert!(again.sheets.iter().any(|k|k.value((0,2)).plain()=="kept"));
    let c=dir.join("b.csv");fs::write(&c,"a;b\n1,5;=2+2\n").unwrap();open(s,&c).unwrap();assert_eq!(seen(p,"B1"),"b");let _=fs::remove_dir_all(&dir);
    // The recovery copy has what was typed.
    put_in(h,p,"D1","safe");super::super::snapshot(s,&std::env::temp_dir()).unwrap();let r=s.recovery.clone().unwrap();assert_eq!(ext(&r),"xlsx");assert_eq!(xlsx::open(&fs::read(&r).unwrap()).unwrap().now().value((0,3)).plain(),"safe");
    super::super::blank(s);assert!(!r.exists());assert!(s.book.is_none()&&!s.edit.is_null());super::super::layout(h,s);done(h,p);
}}
unsafe fn pdf_bytes_of(s:&mut State)->Vec<u8>{unsafe{let _=&s;tools::pdf_bytes(s,None).unwrap()}}
#[test]fn objects_lie_over_the_cells(){unsafe{
    let (h,p)=window(1);let s=&mut *p;on(h,p,"A4:C7");choose_next(&[0]);command(h,p,Cmd::Chart);assert_eq!(sheet(p).items.len(),1,"{}",s.status);let k=s.things.pick.clone().expect("the new chart is chosen");assert!(k.object.chart().is_some());
    let u=sheet(p).used();let e=xlsx::place_of(sheet(p),(u.r1+1,u.c1+1));assert!(k.object.place.x as f32>=e.0*15.0||k.object.place.y as f32>=e.1*15.0,"a new chart covers no filled cells: {:?}",k.object.place);
    // The chart follows its cells.
    let sum=|o:&Object|o.chart().unwrap().series.iter().flat_map(|s|s.vals.clone()).flatten().sum::<f64>();let had=sum(&k.object);choose(h,s,&[]);put_in(h,p,"B5","4200");let now=sum(&sheet(p).items[0].object);assert!((now-had).abs()>900.0,"{had} {now}");command(h,p,Cmd::Undo);assert_eq!(sum(&sheet(p).items[0].object),had);
    let o=Object::new(2400,1200,objects::Kind::Shape(objects::Shape::named("ellipse")));insert(h,s,o,vec![]).unwrap();assert_eq!(sheet(p).items.len(),2);let q=s.things.pick.clone().unwrap();
    // Dragged with the mouse, then copied, put together and taken apart.
    let (ox,oy,z)=origin(h,s).unwrap();let mid=((ox+(q.object.place.x+q.object.w/2) as f32*z) as i32,(oy+(q.object.place.y+q.object.h/2) as f32*z) as i32);assert!(things::press(h,p,mid.0,mid.1));things::drag(h,s,mid.0+60,mid.1+30);things::release(h,s,mid.0+60,mid.1+30);let m=s.things.pick.clone().unwrap();assert!((m.object.place.x-q.object.place.x-900).abs()<260&&(m.object.place.y-q.object.place.y-450).abs()<260,"{:?} {:?}",q.object.place,m.object.place);
    command(h,p,Cmd::Copy);command(h,p,Cmd::PasteText);assert_eq!(sheet(p).items.len(),3,"{}",s.status);let v:Vec<i32>=things::floats(s.edit).iter().map(|f|f.cp).collect();assert_eq!(v.len(),3);choose(h,s,&v[1..]);things::group(h,s).unwrap();assert_eq!(sheet(p).items.len(),2,"{}",s.status);things::ungroup(h,s).unwrap();assert_eq!(sheet(p).items.len(),3);
    let b=again(p);assert_eq!(b.now().items.len(),3);let v:Vec<i32>=things::floats(s.edit).iter().map(|f|f.cp).collect();remove(h,s,&[v[2]]).unwrap();assert_eq!(sheet(p).items.len(),2);command(h,p,Cmd::Undo);assert_eq!(sheet(p).items.len(),3);
    // Rows above move what lies over the cells.
    let was=sheet(p).items[1].at;choose(h,s,&[]);on(h,p,"A1");choose_next(&[1]);sh(h,p,T::Insert);assert_eq!(sheet(p).items[1].at.0,was.0+1);done(h,p);
}}
#[test]fn ready_made_workbooks_have_no_mistakes(){unsafe{
    for n in 0..BOOKS.len(){let b=ready::build(n);for s in &b.sheets{for (r,w) in &s.rows{for (c,x) in &w.cells{assert!(!matches!(x.v,Value::Err(_)),"{} {} {:?}",BOOKS[n],cell_name((*r,*c)),x.v);}}}let (h,p)=window(n);let v=again(p);assert_eq!(v.now().used(),b.now().used(),"{}",BOOKS[n]);let pages=view::plan(&b,b.now()).pages.len();assert!(pages<12,"{} {pages}",BOOKS[n]);done(h,p);}
}}
/// Middle of a cell in pixels of the grid.
unsafe fn middle(s:&mut State,a:&str)->(i32,i32){let d=desk(s);let f=frame_of(d);let r=f.rect(&Rect::one(read_cell(a).unwrap())).unwrap();((r.left+r.right)/2,(r.top+r.bottom)/2)}
unsafe fn mouse(s:&mut State,m:u32,a:(i32,i32)){unsafe{let g=desk(s).grid;SendMessageW(g,m,1,((a.1<<16)|(a.0&0xffff)) as isize);}}
#[test]fn the_mouse_selects_moves_fills_and_sizes(){unsafe{
    let (h,p)=window(1);let s=&mut *p;let a=middle(s,"B5");mouse(s,WM_LBUTTONDOWN,a);mouse(s,WM_LBUTTONUP,a);assert_eq!(desk(s).at(),(4,1));
    let b=middle(s,"C7");mouse(s,WM_LBUTTONDOWN,a);for i in 1..=4{mouse(s,WM_MOUSEMOVE,(a.0+(b.0-a.0)*i/4,a.1+(b.1-a.1)*i/4));}mouse(s,WM_LBUTTONUP,b);assert_eq!(desk(s).area().name(),"B5:C7");
    // The small square at the corner copies into the next cells.
    put_in(h,p,"I2","1");put_in(h,p,"I3","2");on(h,p,"I2:I3");let r=frame_of(desk(s)).rect(&Rect::read("I2:I3").unwrap()).unwrap();let to=middle(s,"I6");mouse(s,WM_LBUTTONDOWN,(r.right-1,r.bottom-1));mouse(s,WM_MOUSEMOVE,to);mouse(s,WM_LBUTTONUP,to);assert_eq!(["I4","I5","I6"].map(|a|seen(p,a)),["3","4","5"]);
    // The edge of the selection moves it.
    on(h,p,"I2:I3");let r=frame_of(desk(s)).rect(&Rect::read("I2:I3").unwrap()).unwrap();let to=middle(s,"K9");mouse(s,WM_LBUTTONDOWN,(r.left,r.top+8));mouse(s,WM_MOUSEMOVE,to);mouse(s,WM_LBUTTONUP,to);assert_eq!((seen(p,"I2").as_str(),seen(p,"K9").as_str(),seen(p,"K10").as_str()),("","1","2"));
    // The line between two headings changes a width; twice makes it fit.
    let f=frame_of(desk(s));let c=f.cols.iter().find(|c|c.i==1).unwrap();let (x,y)=(c.at+c.size-1,f.y0-6);let was=sheet(p).col_px(1);mouse(s,WM_LBUTTONDOWN,(x,y));mouse(s,WM_MOUSEMOVE,(x+40,y));mouse(s,WM_LBUTTONUP,(x+40,y));assert!((sheet(p).col_px(1)-was-40.0).abs()<3.0,"{was} {}",sheet(p).col_px(1));
    // Pointing at cells writes them into a formula.
    on(h,p,"M1");begin(h,s,Some("=SUM("),true);let (a,b)=(middle(s,"B5"),middle(s,"B6"));mouse(s,WM_LBUTTONDOWN,a);mouse(s,WM_MOUSEMOVE,b);mouse(s,WM_LBUTTONUP,b);assert_eq!(read(desk(s).cell),"=SUM(B5:B6");assert!(commit(h,p,false,false));assert_eq!(text(p,"M1"),"=SUM(B5:B6)");
    // Twice on a cell starts writing at its end; the wheel turns the sheet.
    let a=middle(s,"A5");mouse(s,WM_LBUTTONDOWN,a);mouse(s,WM_LBUTTONUP,a);mouse(s,WM_LBUTTONDBLCLK,a);assert!(desk(s).typing.is_some());SendMessageW(desk(s).cell,WM_KEYDOWN,VK_ESCAPE as usize,1);SendMessageW(desk(s).grid,WM_MOUSEWHEEL,(-120i32 as usize)<<16,0);assert!(desk(s).spot().top.0>0);done(h,p);
}}
/// Every sheet and page of real workbooks is painted, and what is written out has the same cells. Needs OFFICE_XLSX.
#[test]fn real_workbooks_through_the_window(){unsafe{
    let Some(dir)=std::env::var_os("OFFICE_XLSX") else{return};let part=|n:&str,d:usize|std::env::var(n).ok().and_then(|v|v.parse().ok()).unwrap_or(d);let (i,n)=(part("OFFICE_SHARD",0),part("OFFICE_SHARDS",1));
    let mut v:Vec<PathBuf>=fs::read_dir(dir).unwrap().flatten().map(|f|f.path()).collect();v.sort();let (h,p)=window(0);let s=&mut *p;let screen=GetDC(null_mut());let mem=CreateCompatibleDC(screen);let bmp=CreateCompatibleBitmap(screen,1300,700);let old=SelectObject(mem,bmp);let (mut good,mut bad)=(0,0);
    for f in v.iter().skip(i).step_by(n){let t=std::time::Instant::now();if let Err(e)=open(s,f){println!("REFUSED {} {e}",f.display());continue;}super::super::layout(h,s);let ids:Vec<u32>=desk(s).b.sheets.iter().filter(|s|s.state==0).map(|s|s.id).collect();
        for id in &ids{show_sheet(h,s,*id);paint(mem,h,s);for i in things::floats(s.edit).iter().take(3).map(|f|f.cp).collect::<Vec<_>>(){choose(h,s,&[i]);paint(mem,h,s);}choose(h,s,&[]);command(h,p,Cmd::Sh(T::Preview));paint(mem,h,s);command(h,p,Cmd::Sh(T::Preview));}
        let cells=|b:&Book|b.sheets.iter().map(|s|(s.name.clone(),s.rows.iter().flat_map(|(r,w)|w.cells.iter().filter(|c|!c.1.v.is_empty()||c.1.f.is_some()).map(|c|((*r,c.0),b.input_text(s.id,(*r,c.0)))).collect::<Vec<_>>()).collect::<Vec<_>>())).collect::<Vec<_>>();
        let kind=if desk(s).kind=="xlsm"{"xlsm"}else{"xlsx"};let b=output(s,kind).unwrap();if cells(&xlsx::open(&b).unwrap())==cells(&desk(s).b){good+=1;}else{bad+=1;println!("BAD {}",f.display());}if t.elapsed().as_secs()>4{println!("SLOW {} {:?}",f.display(),t.elapsed());}}
    println!("SUMMARY window good {good} failed {bad}");SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);ReleaseDC(null_mut(),screen);done(h,p);assert_eq!(bad,0);
}}
#[test]fn light_and_dark_reach_every_window(){unsafe{
    let (a,p)=window(0);let (b,q)=window(1);assert!((*p).dark==(*q).dark&&desk(&mut *q).b.sheets.iter().all(|s|s.grid),"ready-made sheets show their lines");
    let was=(*p).dark;command(a,p,Cmd::FilePage(file_menu::Page::Options));command(a,p,Cmd::FileTheme);command(a,p,Cmd::File);assert!((*p).dark!=was&&(*q).dark!=was);crate::ui::editor::frame::recolour(was);assert!((*p).dark==was&&(*q).dark==was);
    command(a,p,Cmd::Fresh(1,0));let new=tabs::all().into_iter().find(|h|*h!=a&&*h!=b).unwrap();assert!((*tabs::state(new)).deck.is_some()&&(*p).book.is_some(),"something of another kind gets its own tab");
    done(new,tabs::state(new));done(a,p);done(b,q);
}}
/// What the panel shows, as places to click.
unsafe fn painted(h:HWND,p:*mut State)->Vec<(RECT,Hit)>{unsafe{let dc=CreateCompatibleDC(null_mut());let b=CreateCompatibleBitmap(GetDC(null_mut()),1300,860);let o=SelectObject(dc,b);paint(dc,h,&mut *p);SelectObject(dc,o);DeleteObject(b);DeleteDC(dc);desk(&mut *p).hits.clone()}}
#[test]fn a_pivot_table_is_made_and_arranged_with_the_mouse(){unsafe{
    use pivots::Part;use input::{down,up,drag};let (h,p)=window(0);rows(h,p,"A1",&["Date|Region|Product|Units","2024-01-05|North|Tea|10","2024-02-11|South|Tea|4","2024-07-01|North|Coffee|7","2025-01-15|West|Milk|12"]);on(h,p,"B3");
    words(&[None,Some("1"),None]);let t=sh(h,p,T::Pivot(0));assert!(pivot_here(&*p).is_some(),"{t}");command(h,p,Cmd::Tab(0));command(h,p,Cmd::Tab(18));assert_eq!((*p).tab,18);assert_eq!(((*p).tab,desk(&mut *p).b.sheets.len(),desk(&mut *p).at()),(18,2,(2,0)));assert_eq!(pivot_here(&*p).unwrap().source.rect.unwrap().name(),"A1:D5");
    let hit=|p:*mut State,w:Part|{let v=painted(h,p);let r=v.iter().rev().find(|x|x.1==Hit::Pivot(w)).unwrap_or_else(||panic!("{w:?} is not shown")).0;((r.left+r.right)/2,(r.top+r.bottom)/2)};let click=|p:*mut State,w:Part|{let (x,y)=hit(p,w);down(h,p,x,y,false);up(h,p,x,y);};
    // A tick puts words into the rows and numbers into the values.
    click(p,Part::Tick(1));click(p,Part::Tick(3));assert_eq!(((seen(p,"A3"),seen(p,"B3")),(seen(p,"A4"),seen(p,"B4")),(seen(p,"A7"),seen(p,"B7"))),(("Row Labels".into(),"Sum of Units".into()),("North".into(),"17".into()),("Grand Total".into(),"33".into())));
    // Pulled to the columns, then out of the boxes again.
    let (x,y)=hit(p,Part::Field(2));down(h,p,x,y,false);drag(h,&mut *p,x+20,y+20);let _=painted(h,p);let (x,y)=hit(p,Part::Area(1));drag(h,&mut *p,x,y);let _=painted(h,p);up(h,p,x,y);assert_eq!(pivot_here(&*p).unwrap().cols,vec![2],"{}",(*p).status);assert_eq!((seen(p,"B4"),seen(p,"E8")),("Coffee".into(),"33".into()));
    let (x,y)=hit(p,Part::Chip(1,0));down(h,p,x,y,false);drag(h,&mut *p,60,200);up(h,p,60,200);assert!(pivot_here(&*p).unwrap().cols.is_empty());assert_eq!(seen(p,"B7"),"33");
    // Menus of a chip: average instead of the sum, and a share of everything.
    choose_next(&[3,2]);click(p,Part::Chip(3,0));left();assert_eq!((seen(p,"B3"),seen(p,"B4")),("Average of Units".into(),"8.5".into()),"{}",(*p).status);command(h,p,Cmd::Undo);choose_next(&[4,1]);click(p,Part::Chip(3,0));left();assert_eq!(seen(p,"B6"),"36.36%");command(h,p,Cmd::Undo);assert_eq!(seen(p,"B6"),"12");
    // Dates by year and quarter.
    choose_next(&[2]);REPLY.with(|r|r.borrow_mut().push(Answer::Row(1)));sh(h,p,T::Pivot(15));click(p,Part::Tick(0));assert_eq!(pivot_here(&*p).unwrap().rows,vec![1,0]);choose_next(&[6]);REPLY.with(|r|r.borrow_mut().push(Answer::Ticks(vec![true,true,false,false])));let i=pivot_here(&*p).unwrap().rows.iter().position(|f|*f==0).unwrap();pivots::chip_menu(h,p,2,i).unwrap();left();
    let q=pivot_here(&*p).unwrap().clone();assert_eq!((q.rows.clone(),q.fields[4].name.as_str()),(vec![1,4,0],"Years"),"{}",(*p).status);assert_eq!(["A4","A5","A6","A7","B6"].map(|a|seen(p,a)),["North","2024","Qtr1","Qtr3","10"].map(String::from));
    // Only one region; the arrow in the heading asks for the field first.
    on(h,p,"A3");choose_next(&[0]);REPLY.with(|r|r.borrow_mut().push(Answer::Ticks(vec![true,false,false])));sh(h,p,T::FilterHere);assert_eq!(seen(p,"B4"),"17");assert_eq!(["A8","B8"].map(|a|seen(p,a)),["Grand Total","17"].map(String::from));
    // Typing into it is refused; the rows behind a value come as a sheet of their own.
    on(h,p,"B4");begin(h,&mut *p,Some("9"),true);assert!(desk(&mut *p).typing.is_none()&&(*p).status.contains("pivot table"),"{}",(*p).status);let t=sh(h,p,T::Pivot(13));assert_eq!(t,"2 rows behind this value.");assert_eq!((seen(p,"B2"),seen(p,"D3")),("North".into(),"7".into()));command(h,p,Cmd::Undo);
    for n in [8,9]{let i=desk(&mut *p).b.sheets.iter().find(|s|!s.pivots.is_empty()).unwrap().id;show_sheet(h,&mut *p,i);on(h,p,"A3");sh(h,p,T::Pivot(n));}choose_next(&[1]);let t=sh(h,p,T::Pivot(4));assert_eq!((pivot_here(&*p).unwrap().form,t.as_str()),(1,""));let t=sh(h,p,T::Pivot(10));assert!(pivot_here(&*p).unwrap().again,"{t}");choose_next(&[1]);sh(h,p,T::Pivot(5));choose_next(&[3]);sh(h,p,T::Pivot(6));choose_next(&[30]);sh(h,p,T::Pivot(7));words(&[Some("Units by region"),Some("0")]);let t=sh(h,p,T::Pivot(12));let q=pivot_here(&*p).unwrap().clone();assert_eq!((q.flags,q.form,q.again,q.top,q.grand,q.look.as_str(),q.name.as_str(),q.missing.as_str()),(15,1,true,false,(false,true),"PivotStyleMedium2","Units by region","0"),"{t}");
    // Refreshing follows the list; the file keeps it all.
    let first=desk(&mut *p).b.sheets.iter().find(|s|s.pivots.is_empty()).unwrap().id;desk(&mut *p).b.act("Type",|b|b.enter(first,(1,3),"110")).unwrap();let t=sh(h,p,T::Pivot(2));assert!(t.starts_with("The pivot table shows"),"{t}");let c=again(p);let s=c.sheets.iter().find(|s|!s.pivots.is_empty()).unwrap();assert_eq!((s.pivots[0].name.as_str(),s.pivots[0].why.as_str(),s.pivots[0].form),("Units by region","",1));assert!(s.rows.values().any(|r|r.cells.iter().any(|c|c.1.v==Value::Num(117.0))));
    sh(h,p,T::Pivot(1));assert_eq!(pivots::room(desk(&mut *p)),0);let t=sh(h,p,T::Pivot(3));assert_eq!(t,"1 pivot table refreshed.");sh(h,p,T::Pivot(14));assert!(sheet(p).pivots.is_empty()&&sheet(p).rows.values().all(|r|r.cells.iter().all(|c|c.1.v.is_empty())));assert_eq!((*p).tab,0);done(h,p);
}}

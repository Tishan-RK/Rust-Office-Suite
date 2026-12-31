//! Pivot tables in the window: the panel with the fields, their menus and the commands of the Pivot tab.
use super::*;use super::pick as list;use crate::pivot::{self,Data,Field as Col,Group,Items,Key,Pivot,Records,Source,VALUES};use forms::Field;
/// Something in the panel that can be clicked. Boxes: 0 filters, 1 columns, 2 rows, 3 values.
#[derive(Clone,Copy,Debug,PartialEq)]pub(super) enum Part{Pane,Close,Tick(usize),Field(usize),Chip(u8,usize),Area(u8)}
/// A field that is pulled to another place.
#[derive(Clone,Copy,Debug,PartialEq)]pub(super) struct Pull{pub field:i32,pub from:Option<(u8,usize)>,pub start:(i32,i32),pub moved:bool}
const BOXES:[&str;4]=["Filters","Columns","Rows","Values"];
pub(super) fn index(d:&Desk)->Option<usize>{if d.preview.is_some(){return None;}d.b.pivot_at(d.id(),d.at())}
pub(in crate::ui::editor) fn here(s:&State)->Option<&Pivot>{let d=s.book.as_ref()?;index(d).map(|i|&d.b.now().pivots[i])}
/// How much of the window the panel takes.
pub(super) fn room(d:&Desk)->i32{if d.panel&&index(d).is_some(){(d.size.2*272/96).min(d.size.0/2)}else{0}}
fn number_field(p:&Pivot,f:usize)->bool{let q=&p.fields[f];let i=q.base.unwrap_or(f);p.records.as_ref().is_some_and(|r|{let mut n=0;let mut t=0;for l in r.rows.iter().take(2000){match l.get(i){Some(Value::Num(_))=>n+=1,Some(Value::Empty)|None=>{},_=>t+=1}}n>0&&t==0})}
fn dated(p:&Pivot,f:usize)->bool{let i=p.fields[f].base.unwrap_or(f);p.records.as_ref().is_some_and(|r|r.nums.get(i).is_some_and(|c|!c.is_empty()&&number::code(c).is_date()))}
fn title(p:&Pivot,f:i32)->String{if f<0{"Values".into()}else{p.fields.get(f as usize).map_or(String::new(),|f|f.name.clone())}}
/// Fields in one of the boxes.
fn inside(p:&Pivot,k:u8)->Vec<i32>{match k{0=>p.pages.iter().map(|f|*f as i32).collect(),1=>p.cols.clone(),2=>p.rows.clone(),_=>p.data.iter().map(|d|d.field as i32).collect()}}
fn chip(p:&Pivot,k:u8,i:usize)->String{if k==3{p.data.get(i).map_or(String::new(),|d|d.name.clone())}else{inside(p,k).get(i).map_or(String::new(),|f|title(p,*f))}}
/// Sorting by a value follows that value when the values change places.
fn data_changed(p:&mut Pivot,old:&[Data]){let now:Vec<String>=p.data.iter().map(|d|d.name.clone()).collect();for f in &mut p.fields{if let Some(b)=f.by{f.by=old.get(b).and_then(|d|now.iter().position(|n|*n==d.name));if f.by.is_none(){f.sort=1;}}}}
fn value_name(p:&Pivot,f:usize,how:u8,but:Option<usize>)->String{let base=format!("{} {}",pivot::WAYS[how as usize].2,p.fields[f].name);let taken=|n:&str|p.fields.iter().any(|f|f.name.eq_ignore_ascii_case(n))||p.data.iter().enumerate().any(|(i,d)|Some(i)!=but&&d.name.eq_ignore_ascii_case(n));if !taken(&base){return base;}(2..).map(|i|format!("{base}{i}")).find(|n|!taken(n)).unwrap()}
fn drop_field(p:&mut Pivot,f:i32){p.rows.retain(|x|*x!=f);p.cols.retain(|x|*x!=f);p.pages.retain(|x|*x as i32!=f);}
/// Put a field into a box, before the entry at `at`.
pub(super) fn put(p:&mut Pivot,field:i32,k:u8,at:usize,from:Option<(u8,usize)>){
    let old=p.data.clone();if field==VALUES{if k==1||k==2{p.rows.retain(|f|*f!=VALUES);p.cols.retain(|f|*f!=VALUES);if k==1{p.cols.push(VALUES);}else{p.rows.push(VALUES);}}return;}
    if k==3{if let Some((3,i))=from{if i<p.data.len(){let d=p.data.remove(i);let at=if at>i{at-1}else{at};p.data.insert(at.min(p.data.len()),d);}}else{if from.is_some(){drop_field(p,field);}let f=field as usize;let how=if number_field(p,f)&&p.fields[f].group==Group::None{0}else{1};let name=value_name(p,f,how,None);let num=String::new();p.data.insert(at.min(p.data.len()),Data{field:f,name,how,show:0,num});}}
    else{if let Some((3,i))=from&&i<p.data.len(){p.data.remove(i);}let mut at=at;if let Some((b,i))=from&&b==k&&i<at{at-=1;}drop_field(p,field);match k{0=>{p.pages.insert(at.min(p.pages.len()),field as usize);}_=>{let v=if k==1{&mut p.cols}else{&mut p.rows};let end=v.len()-v.contains(&VALUES) as usize;v.insert(at.min(end),field);}}if k>0{let q=&mut p.fields[field as usize];if let Some(k)=q.pick.take(){let _=k;}}}
    data_changed(p,&old);pivot::settle(p);
}
pub(super) fn take_out(p:&mut Pivot,k:u8,i:usize){let old=p.data.clone();match k{3=>{if i<p.data.len(){p.data.remove(i);}}_=>{if let Some(f)=inside(p,k).get(i).copied(){if f==VALUES{p.data.truncate(1);}else{drop_field(p,f);}}}}data_changed(p,&old);pivot::settle(p);}
/// Columns grow with what the table shows.
pub(super) fn fit(b:&mut Book,id:u32,i:usize){let Some(w)=b.sheet(id).and_then(|s|s.pivots.get(i)).map(|p|p.whole()) else{return};for c in w.c0..=w.c1.min(w.c0+80){let s=b.sheet(id).unwrap().clone();if let Some(px)=view::best_width(b,&s,c,Some((w.r0,w.r1)))&&px+2.0>s.col_px(c){b.sheet_mut(id).unwrap().change_column(c,c,&|q|{q.hidden=false;q.width=Some(px_width((px+2.0).min(420.0)));});}}}
/// One undoable change of the table under the cursor.
unsafe fn change(hwnd:HWND,p:*mut State,label:&str,fresh:bool,f:impl FnOnce(&mut Pivot)->Out)->bool{unsafe{
    let d=desk(&mut *p);let Some(i)=index(d) else{(*p).status="Click into a pivot table first.".into();return false};let id=d.id();let mut q=d.b.now().pivots[i].clone();if !q.why.is_empty(){(*p).status=format!("This pivot table is kept as it is, because it uses {}.",q.why);repaint(hwnd,&*p);return false;}
    if let Err(e)=f(&mut q){(*p).status=e;repaint(hwnd,&*p);return false;}let ok=run(hwnd,p,label,|b,_,_|{b.pivot_fill(id,i,q,fresh)?;fit(b,id,i);Ok(())}).is_some();
    let d=desk(&mut *p);if ok&&let Some(q)=d.b.now().pivots.get(i)&&!q.whole().has(d.at()){let a=q.rect.start();select(hwnd,&mut *p,a,false,false);}repaint(hwnd,&*p);ok
}}
/// The lines of the list, read again when the file did not say them.
fn lines_of(d:&Desk,p:&Pivot)->Out<Arc<Records>>{if let Some(r)=&p.records{return Ok(r.clone());}pivot::gather(&d.b,p).or_else(|e|pivot::stored(&d.b.pack,p).ok_or(e)).map(Arc::new)}
unsafe fn current(p:*mut State)->Out<(Pivot,Arc<Records>)>{unsafe{let d=desk(&mut *p);let i=index(d).ok_or("Click into a pivot table first.")?;let mut q=d.b.now().pivots[i].clone();if !q.why.is_empty(){return Err(format!("This pivot table is kept as it is, because it uses {}.",q.why));}let r=lines_of(d,&q)?;q.records=Some(r.clone());Ok((q,r))}}
fn rows_of(v:Vec<(String,String)>)->Vec<(String,String,String)>{v.into_iter().map(|(a,b)|(a,b,String::new())).collect()}

// ---- commands
pub(in crate::ui::editor) const NAMES:[(&str,&str);16]=[("Pivot table","Add up a list by the values of its columns, and turn it as you like"),("Fields","Show or hide the panel with the fields"),("Refresh","Read the list again · Alt+F5"),("Refresh all","Read the lists of all pivot tables again"),("Layout","Fields below each other or in columns of their own"),("Subtotals","Totals for each group, above or below it"),("Grand totals","A last row and a last column for everything"),("Styles","Colours of the pivot table"),("Shaded rows","Shade every other row"),("Shaded columns","Shade every other column"),("Repeat names","Write the name of a group on each of its rows"),("Change list","Use another list or more rows"),("Name, empty cells","Name of the table, and what stands where nothing was found"),("Show the rows","Copy the rows behind this value to a new sheet"),("Delete","Remove the pivot table; the list stays"),("Arrange fields","Choose the place of each field from a list")];
pub(in crate::ui::editor) unsafe fn act(hwnd:HWND,p:*mut State,n:u8)->Out{unsafe{
    match n{
        0=>insert(hwnd,p)?,
        1=>{let s=&mut *p;let d=desk(s);d.panel=!d.panel;place(s);repaint(hwnd,s);}
        2=>{if change(hwnd,p,"Refresh",true,|_|Ok(())){(*p).status="The pivot table shows its list as it is now.".into();}}
        3=>{let d=desk(&mut *p);let l:Vec<(u32,usize,Pivot)>=d.b.sheets.iter().flat_map(|s|s.pivots.iter().enumerate().filter(|p|p.1.why.is_empty()).map(|(i,p)|(s.id,i,p.clone())).collect::<Vec<_>>()).collect();if l.is_empty(){return Err("There is no pivot table to refresh.".into());}let n=l.len();if run(hwnd,p,"Refresh all",|b,_,_|{for (id,i,q) in l{let name=q.name.clone();b.pivot_fill(id,i,q,true).map_err(|e|format!("{name}: {e}"))?;fit(b,id,i);}Ok(())}).is_some(){(*p).status=format!("{n} pivot table{} refreshed.",if n==1{""}else{"s"});}}
        4=>{let (q,_)=current(p)?;if let Some(k)=dropdown::simple(hwnd,&["Compact: fields below each other","Outline: a column for each field","Table: a column for each field, totals below"],Some(q.form as usize),Some(Cmd::Sh(Sh::Pivot(4)))){change(hwnd,p,"Layout",false,|q|{q.form=k as u8;q.top=k<2;q.tall=k>0&&q.data.len()>1;Ok(())});}}
        5=>{let (q,_)=current(p)?;let on=q.rows.iter().filter(|f|**f>=0).any(|f|q.fields[*f as usize].sub);if let Some(k)=dropdown::simple(hwnd,&["No subtotals","Below each group","Above each group"],Some(if !on{0}else if q.top&&q.form<2{2}else{1}),Some(Cmd::Sh(Sh::Pivot(5)))){change(hwnd,p,"Subtotals",false,|q|{for f in q.rows.iter().chain(&q.cols).filter(|f|**f>=0){q.fields[*f as usize].sub=k>0;}q.top=k==2;Ok(())});}}
        6=>{let (q,_)=current(p)?;let now=match q.grand{(true,true)=>0,(false,false)=>1,(true,false)=>2,_=>3};if let Some(k)=dropdown::simple(hwnd,&["Rows and columns","None","Only the last column","Only the last row"],Some(now),Some(Cmd::Sh(Sh::Pivot(6)))){change(hwnd,p,"Grand totals",false,|q|{q.grand=[(true,true),(false,false),(true,false),(false,true)][k];Ok(())});}}
        7=>{let (q,_)=current(p)?;let l:Vec<String>=std::iter::once("No style".to_owned()).chain(["Light","Medium","Dark"].iter().flat_map(|f|(1..=28).map(move|i|format!("{f} {i}")))).collect();let on=l.iter().position(|n|format!("PivotStyle{}",n.replace(' ',""))==q.look).unwrap_or(0);let v:Vec<&str>=l.iter().map(String::as_str).collect();if let Some(k)=dropdown::simple(hwnd,&v,Some(on),Some(Cmd::Sh(Sh::Pivot(7)))){change(hwnd,p,"Style",false,|q|{q.look=if k==0{String::new()}else{format!("PivotStyle{}",l[k].replace(' ',""))};Ok(())});}}
        8=>{change(hwnd,p,"Shaded rows",false,|q|{q.flags^=4;Ok(())});}9=>{change(hwnd,p,"Shaded columns",false,|q|{q.flags^=8;Ok(())});}
        10=>{let (q,_)=current(p)?;if q.form==0{return Err("Choose the outline or table layout first; then names can repeat.".into());}change(hwnd,p,"Repeat names",false,|q|{q.again=!q.again;Ok(())});}
        11=>{let (q,_)=current(p)?;let d=desk(&mut *p);let now=if !q.source.name.is_empty(){q.source.name.clone()}else if let (Some(s),Some(r))=(q.source.sheet,q.source.rect){tools::range_text(&d.b,0,s,&r)}else{String::new()};let Some(v)=forms::ask(hwnd,"List of the pivot table","Cells with headings in the first row, or the name of a table.",&[Field::Line("List",now)]) else{return Ok(())};let s=source(d,&v[0])?;change(hwnd,p,"Change list",true,|q|{q.source=s;Ok(())});}
        12=>{let (q,_)=current(p)?;let Some(v)=forms::ask(hwnd,"Pivot table","",&[Field::Line("Name",q.name.clone()),Field::Line("In empty cells",q.missing.clone())]) else{return Ok(())};let n=v[0].trim().to_owned();if n.is_empty(){return Err("Enter a name.".into());}let d=desk(&mut *p);if !n.eq_ignore_ascii_case(&q.name)&&d.b.sheets.iter().any(|s|s.pivots.iter().any(|p|p.name.eq_ignore_ascii_case(&n))){return Err(format!("There is a pivot table {n} already."));}change(hwnd,p,"Name",false,|q|{q.name=n;q.missing=v[1].trim().into();Ok(())});}
        13=>details(hwnd,p)?,
        14=>{let d=desk(&mut *p);let i=index(d).ok_or("Click into a pivot table first.")?;if run(hwnd,p,"Delete pivot table",|b,id,_|b.pivot_drop(id,i)).is_some(){(*p).status="The pivot table was deleted. Its list is unchanged.".into();}}
        _=>arrange(hwnd,p)?,
    }Ok(())
}}
/// A range, a named range or a table that somebody wrote down.
fn source(d:&Desk,t:&str)->Out<Source>{let t=t.trim();let no="Enter a range such as Sheet1!A1:D20, or the name of a table.";if let Some((_,q))=d.b.find_table(t){return Ok(Source{name:q.name.clone(),..Source::default()});}match calc::parse(t,&d.b){Ok(Node::Ref(r))=>Ok(Source{sheet:Some(r.sheet.unwrap_or(d.id())),rect:Some(r.rect()),name:String::new()}),Ok(Node::Name(_,n)) if matches!(d.b.name(None,d.id(),&n),Some(Node::Ref(_)))=>Ok(Source{sheet:Some(d.id()),name:n.to_string(),rect:None}),_=>Err(no.into())}}
unsafe fn insert(hwnd:HWND,p:*mut State)->Out{unsafe{
    let d=desk(&mut *p);let sheet=d.b.now().clone();let (id,at,area)=(sheet.id,d.at(),d.area());let first=if let Some(t)=sheet.table_at(at).filter(|t|t.head){t.name.clone()}else{let r=if area.single(){d.b.region(id,at)}else{d.b.inner(id,area)};if r.rows()<2{String::new()}else{tools::range_text(&d.b,0,id,&r)}};
    let Some(v)=forms::ask(hwnd,"New pivot table","The list needs a heading in every column.",&[Field::Line("List",first),Field::Check("On a new sheet",true),Field::Line("Otherwise at this cell",String::new())]) else{return Ok(())};let src=source(d,&v[0])?;let new=v[1]=="1";
    let to=if new{(id,(2,0))}else{match calc::parse(v[2].trim(),&d.b){Ok(Node::Ref(r))=>(r.sheet.unwrap_or(id),r.rect().start()),_=>return Err("Enter the cell where the pivot table begins, or let it have a new sheet.".into())}};
    let made=run(hwnd,p,"Pivot table",|b,_,_|{let mut to=to;if new{if b.locked{return Err("The structure of this workbook is protected.".into());}let at=b.active;to.0=b.add_sheet(at);b.active=at;}let q=Pivot{name:b.pivot_name(),rect:Rect::one(to.1),source:src,..Pivot::default()};let i=b.sheet(to.0).ok_or("This sheet is gone.")?.pivots.len();b.pivot_fill(to.0,i,q,true)?;b.active=b.sheets.iter().position(|s|s.id==to.0).unwrap();Ok(to)});
    if let Some((id,at))=made{let s=&mut *p;desk(s).panel=true;show_sheet(hwnd,s,id);select(hwnd,s,at,false,false);s.tab=18;place(s);focus(s);s.status="Tick the fields on the right, or drag them to the boxes.".into();repaint(hwnd,s);}Ok(())
}}
unsafe fn details(hwnd:HWND,p:*mut State)->Out{unsafe{
    let (q,_)=current(p)?;let d=desk(&mut *p);let r=pivot::behind(&q,d.at()).filter(|r|!r.rows.is_empty()).ok_or("Click on a value of the pivot table first.")?;let n=r.rows.len();if n+1>ROWS as usize{return Err("There are too many rows for one sheet.".into());}
    let made=run(hwnd,p,"Show the rows",|b,_,_|{if b.locked{return Err("The structure of this workbook is protected.".into());}let id=b.add_sheet(b.active);let st:Vec<u32>=r.nums.iter().map(|c|if c.is_empty(){0}else{let mut s=(**b.style(0)).clone();s.num=c.as_str().into();b.intern(s)}).collect();
        for (x,t) in r.names.iter().enumerate(){b.set(id,(0,x as u32),crate::book::Cell{v:Value::text(t),..Default::default()});}for (y,l) in r.rows.iter().enumerate(){for (x,v) in l.iter().enumerate(){if !v.is_empty(){b.set(id,(y as u32+1,x as u32),crate::book::Cell{v:v.clone(),style:st.get(x).copied().unwrap_or(0),..Default::default()});}}}
        let all=Rect{r0:0,c0:0,r1:n as u32,c1:r.names.len() as u32-1};b.table_new(id,all,true,"TableStyleMedium2")?;for c in 0..=all.c1.min(80){let s=b.sheet(id).unwrap().clone();if let Some(px)=view::best_width(b,&s,c,Some((0,n.min(500) as u32))){b.sheet_mut(id).unwrap().change_column(c,c,&|q|q.width=Some(px_width(px.clamp(40.0,420.0))));}}Ok(id)});
    if let Some(id)=made{show_sheet(hwnd,&mut *p,id);(*p).status=format!("{n} row{} behind this value.",if n==1{""}else{"s"});repaint(hwnd,&*p);}Ok(())
}}
/// The same as the panel, for the keyboard.
unsafe fn arrange(hwnd:HWND,p:*mut State)->Out{unsafe{
    let (q,_)=current(p)?;let place=|f:usize|(0..4u8).filter(|k|inside(&q,*k).contains(&(f as i32))).map(|k|BOXES[k as usize]).collect::<Vec<_>>().join(", ");let l=(0..q.fields.len()).map(|f|(q.fields[f].name.clone(),place(f))).collect();
    let Some(list::Answer::Row(f))=list::ask(hwnd,"Fields",&[],rows_of(l),None,None) else{return Ok(())};let Some(k)=dropdown::simple(hwnd,&["Filters","Columns","Rows","Values","Not used","More for this field"],None,None) else{return Ok(())};
    if k==5{let b=(0..4u8).find_map(|k|inside(&q,k).iter().position(|x|*x==f as i32).map(|i|(k,i))).ok_or("Put the field into a box first.")?;chip_menu(hwnd,p,b.0,b.1)}else{change(hwnd,p,"Fields",false,|q|{if k==4{drop_field(q,f as i32);while let Some(i)=q.data.iter().position(|d|d.field==f){take_out(q,3,i);}pivot::settle(q);}else{put(q,f as i32,k as u8,usize::MAX,None);}Ok(())});Ok(())}
}}

// ---- menus of a field
pub(super) unsafe fn chip_menu(hwnd:HWND,p:*mut State,k:u8,i:usize)->Out{unsafe{
    let (q,_)=current(p)?;let v=inside(&q,k);let Some(f)=v.get(i).copied() else{return Ok(())};let own=if k==3{(k,i)}else{(k,i)};let last=v.len();let mut m:Vec<(&str,u8)>=vec![];if i>0{m.push(("Move up",0));}if i+1<last{m.push(("Move down",1));}
    for (n,c) in [("To the filters",10),("To the columns",11),("To the rows",12),("To the values",13)]{if c-10!=k&&(f>=0||c==11||c==12){m.push((n,c));}}
    if k==3{m.extend([("Work out",20),("Show as",21),("Number format",22),("Rename",23)]);}else if f>=0{m.extend([("Choose entries",30),("Sort",31)]);if number_field(&q,f as usize)||q.fields[f as usize].group!=Group::None{m.push(("Group",32));}if k>0{m.push((if q.fields[f as usize].sub{"No subtotals"}else{"Subtotals"},33));}}
    m.push(("Remove",40));let names:Vec<&str>=m.iter().map(|m|m.0).collect();let Some(n)=dropdown::simple(hwnd,&names,None,None) else{return Ok(())};
    match m[n].1{
        0=>{change(hwnd,p,"Fields",false,|q|{put(q,f,k,i-1,Some(own));Ok(())});}1=>{change(hwnd,p,"Fields",false,|q|{put(q,f,k,i+2,Some(own));Ok(())});}
        c@10..=13=>{change(hwnd,p,"Fields",false,|q|{put(q,f,c-10,usize::MAX,Some(own));Ok(())});}
        20=>{let l:Vec<&str>=pivot::WAYS.iter().map(|w|w.0).collect();if let Some(n)=dropdown::simple(hwnd,&l,Some(q.data[i].how as usize),None){change(hwnd,p,"Work out",false,|q|{let old=value_name(q,q.data[i].field,q.data[i].how,Some(i));let auto=q.data[i].name.trim_end_matches(|c:char|c.is_ascii_digit())==old.trim_end_matches(|c:char|c.is_ascii_digit());q.data[i].how=n as u8;if auto{q.data[i].name=value_name(q,q.data[i].field,n as u8,Some(i));}Ok(())});}}
        21=>{let l:Vec<&str>=pivot::SHOWS.iter().map(|w|w.0).collect();if let Some(n)=dropdown::simple(hwnd,&l,Some(q.data[i].show as usize),None){change(hwnd,p,"Show as",false,|q|{q.data[i].show=n as u8;Ok(())});}}
        22=>{const F:[(&str,&str);8]=[("General",""),("1,234","#,##0"),("1,234.56","#,##0.00"),("$1,234.56","$#,##0.00"),("12%","0%"),("12.34%","0.00%"),("Date","yyyy-mm-dd"),("Own format","")];let l:Vec<&str>=F.iter().map(|f|f.0).collect();if let Some(n)=dropdown::simple(hwnd,&l,None,None){let c=if n==7{let Some(v)=forms::ask(hwnd,"Number format","For example #,##0.00 or 0.0%.",&[Field::Line("Format",q.data[i].num.clone())]) else{return Ok(())};v[0].trim().to_owned()}else{F[n].1.into()};change(hwnd,p,"Number format",false,|q|{q.data[i].num=c;Ok(())});}}
        23=>{if let Some(v)=forms::ask(hwnd,"Name of this value","",&[Field::Line("Name",q.data[i].name.clone())]){let n=v[0].trim().to_owned();if n.is_empty(){return Err("Enter a name.".into());}if q.fields.iter().any(|f|f.name.eq_ignore_ascii_case(&n))||q.data.iter().enumerate().any(|(j,d)|j!=i&&d.name.eq_ignore_ascii_case(&n)){return Err("There is a field with this name already. Try another one, or add a space to it.".into());}change(hwnd,p,"Rename",false,|q|{q.data[i].name=n;Ok(())});}}
        30=>entries(hwnd,p,f as usize)?,31=>sort(hwnd,p,f as usize)?,32=>group(hwnd,p,f as usize)?,33=>{change(hwnd,p,"Subtotals",false,|q|{q.fields[f as usize].sub^=true;Ok(())});}
        _=>{change(hwnd,p,"Remove field",false,|q|{take_out(q,k,i);Ok(())});}
    }Ok(())
}}
unsafe fn sort(hwnd:HWND,p:*mut State,f:usize)->Out{unsafe{
    let (q,_)=current(p)?;let mut l=vec!["Smallest first, A to Z".to_owned(),"Largest first, Z to A".into()];for d in &q.data{l.push(format!("Largest {} first",d.name));l.push(format!("Smallest {} first",d.name));}let v:Vec<&str>=l.iter().map(String::as_str).collect();let x=&q.fields[f];let on=match (x.sort,x.by){(0,_)=>None,(s,None)=>Some(s as usize-1),(s,Some(d))=>Some(2+d*2+(s==1) as usize)};
    if let Some(n)=dropdown::simple(hwnd,&v,on,None){change(hwnd,p,"Sort",false,|q|{let x=&mut q.fields[f];if n<2{x.sort=n as u8+1;x.by=None;}else{x.by=Some((n-2)/2);x.sort=if (n-2)%2==0{2}else{1};}Ok(())});}Ok(())
}}
/// Which entries of a field count.
unsafe fn entries(hwnd:HWND,p:*mut State,f:usize)->Out{unsafe{
    let (q,r)=current(p)?;let it:Items=pivot::items(&q,f,&r);let x=&q.fields[f];let on=|k:&Key|x.pick.as_ref().map_or(!x.hide.contains(k),|p|p==k);let ticks:Vec<bool>=it.keys.iter().map(on).collect();let l=it.keys.iter().map(|k|(pivot::label(x,k,it.span),String::new())).collect();
    let d=desk(&mut *p);let fr=frame_of(d);let place=fr.rect(&Rect::one(d.at())).map(|q|{let mut o=POINT{x:q.left,y:q.bottom};ClientToScreen(d.grid,&mut o);(o.x,o.y)});
    let Some(a)=list::ask(hwnd,&x.name,&["Sort","Show everything"],rows_of(l),Some(ticks),place) else{return Ok(())};
    let v=match a{list::Answer::Action(0)=>return sort(hwnd,p,f),list::Answer::Action(_)=>vec![true;it.keys.len()],list::Answer::Ticks(v)=>v,_=>return Ok(())};if !v.iter().any(|x|*x){return Err("Tick at least one entry.".into());}
    let gone:Vec<Key>=it.keys.iter().zip(&v).filter(|x|!*x.1).map(|x|x.0.clone()).collect();let one=(v.iter().filter(|x|**x).count()==1&&v.len()>1&&q.pages.contains(&f)).then(||it.keys[v.iter().position(|x|*x).unwrap()].clone());
    change(hwnd,p,"Choose entries",false,|q|{let x=&mut q.fields[f];x.pick=one.clone();x.hide=if one.is_some(){vec![]}else{gone};Ok(())});Ok(())
}}
pub(super) unsafe fn filter(hwnd:HWND,p:*mut State)->Out{unsafe{
    let (q,_)=current(p)?;let d=desk(&mut *p);let at=d.at();let f=q.field_at(at).ok_or("Click on an arrow of the pivot table first.")?;let list:Vec<i32>=if q.form==0&&at.0>=q.rect.r0{if at.1<q.rect.c0+q.heads.1{&q.rows}else{&q.cols}.iter().copied().filter(|f|*f>=0).collect()}else{vec![f as i32]};
    let f=if list.len()>1{let n:Vec<String>=list.iter().map(|f|title(&q,*f)).collect();let v:Vec<&str>=n.iter().map(String::as_str).collect();match dropdown::simple(hwnd,&v,None,None){Some(i)=>list[i] as usize,None=>return Ok(())}}else{f};entries(hwnd,p,f)
}}
/// Fields made from another one go away again, and the places of the others stay right.
fn ungroup(q:&mut Pivot,base:usize){let mut to=vec![None;q.fields.len()];let mut keep=vec![];for (i,f) in std::mem::take(&mut q.fields).into_iter().enumerate(){if f.base!=Some(base){to[i]=Some(keep.len());keep.push(f);}}q.fields=keep;let mv=|v:&[i32]|v.iter().filter_map(|f|if *f<0{Some(*f)}else{to[*f as usize].map(|n|n as i32)}).collect::<Vec<_>>();q.rows=mv(&q.rows);q.cols=mv(&q.cols);q.pages=q.pages.iter().filter_map(|f|to[*f]).collect();let old=q.data.clone();q.data=q.data.iter().filter_map(|d|to[d.field].map(|f|Data{field:f,..d.clone()})).collect();data_changed(q,&old);let x=&mut q.fields[base];x.group=Group::None;x.hide.clear();x.pick=None;x.order.clear();}
pub(super) fn group_dates(q:&mut Pivot,f:usize,on:[bool;4]){
    let k=if inside(q,1).contains(&(f as i32)){1u8}else if q.pages.contains(&f){0}else{2};ungroup(q,f);let levels:Vec<u8>=(0..4).filter(|i|on[*i as usize]).map(|i|i+1).collect();let Some(last)=levels.last().copied() else{return};let base=q.fields[f].clone();q.fields[f].group=Group::Date(last);q.fields[f].sort=1;
    let mut at=inside(q,k).iter().position(|x|*x==f as i32);if at.is_none(){put(q,f as i32,k,usize::MAX,None);at=inside(q,k).iter().position(|x|*x==f as i32);}for l in &levels[..levels.len()-1]{let n=["Years","Quarters","Months","Days"][*l as usize-1];let name=if q.fields.iter().any(|f|f.name.eq_ignore_ascii_case(n)){format!("{n} ({})",base.name)}else{n.to_owned()};q.fields.push(Col{name,base:Some(f),group:Group::Date(*l),sort:1,sub:true,..Col::default()});let new=q.fields.len() as i32-1;put(q,new,k,at.unwrap_or(0),None);at=at.map(|a|a+1);}
}
unsafe fn group(hwnd:HWND,p:*mut State,f:usize)->Out{unsafe{
    let (q,r)=current(p)?;let f=q.fields[f].base.unwrap_or(f);
    if dated(&q,f){let had=|k:u8|q.fields.iter().enumerate().any(|(i,x)|(i==f||x.base==Some(f))&&x.group==Group::Date(k));let any=(1..5).any(had);let ticks=(1..5u8).map(|k|if any{had(k)}else{k==1||k==3}).collect();let Some(a)=list::ask(hwnd,"Group dates by",&["Do not group"],rows_of(["Years","Quarters","Months","Days"].iter().map(|n|(n.to_string(),String::new())).collect()),Some(ticks),None) else{return Ok(())};let v=match a{list::Answer::Ticks(v)=>[v[0],v[1],v[2],v[3]],_=>[false;4]};change(hwnd,p,"Group",false,|q|{group_dates(q,f,v);Ok(())});return Ok(());}
    let nums:Vec<f64>=r.rows.iter().filter_map(|l|if let Some(Value::Num(n))=l.get(f){Some(*n)}else{None}).collect();if nums.is_empty(){return Err("Only dates and numbers can be grouped.".into());}let (lo,hi)=nums.iter().fold((f64::INFINITY,f64::NEG_INFINITY),|o,v|(o.0.min(*v),o.1.max(*v)));let by=10f64.powf(((hi-lo).max(1.0)/2.0).log10().floor());let (a,z,s)=match q.fields[f].group{Group::Step{from,to,by}=>(from,to,by),_=>((lo/by).floor()*by,hi,by)};let t=number::plain;
    let Some(v)=forms::ask(hwnd,"Group numbers","A step of 0 ends the groups.",&[Field::Line("From",t(a)),Field::Line("To",t(z)),Field::Line("Step",t(s))]) else{return Ok(())};let n=|i:usize|number::typed(v[i].trim()).map(|v|v.0).ok_or("Enter numbers.");let (a,z,s)=(n(0)?,n(1)?,n(2)?);if s>0.0&&(z<=a||(z-a)/s>5000.0){return Err("The end must lie behind the start, with at most 5,000 steps between.".into());}
    change(hwnd,p,"Group",false,|q|{let x=&mut q.fields[f];x.group=if s>0.0{Group::Step{from:a,to:z,by:s}}else{Group::None};x.hide.clear();x.pick=None;x.order.clear();x.sort=1;Ok(())});Ok(())
}}

// ---- the panel
pub(super) unsafe fn panel(dc:HDC,d:&mut Desk,f:&Frame,t:&Theme){unsafe{
    if room(d)==0{return;}let Some(i)=index(d) else{return};let q=d.b.now().pivots[i].clone();let c=Canvas{dc,dpi:d.size.2};let l=|v:i32|v*96/d.size.2;let (x,w,h)=(l(f.w),l(d.size.0)-l(f.w),l(f.h));let part=|p:Part|Hit::Pivot(p);block(dc,f.w,0,d.size.0,f.h,t.ribbon);block(dc,f.w,0,f.w+1,f.h,t.line);d.hits.push((c.rect(x,0,w,h),part(Part::Pane)));
    c.text(x+14,6,w-60,26,"Pivot table fields",14,t.ink,600,DT_LEFT|DT_END_ELLIPSIS);if d.hot==Some(part(Part::Close)){c.box_fill(x+w-34,7,26,24,t.hover,4);}c.icon(x+w-34,7,26,24,0xe711,10,t.ink);d.hits.push((c.rect(x+w-34,7,26,24),part(Part::Close)));
    if !q.why.is_empty(){words(dc,RECT{left:c.rect(x+14,0,1,1).left,top:c.rect(0,40,1,1).top,right:c.rect(x+w-14,0,1,1).left,bottom:c.rect(0,200,1,1).top},&format!("This pivot table is kept as it is, because it uses {}.",q.why),f.px(12.0),t.muted,400,DT_LEFT|DT_WORDBREAK);return;}
    let boxes=((h-64)*56/100).max(170);let (top,end)=(38,h-boxes-10);let n=q.fields.len() as i32;let row=24;let fits=((end-top)/row).max(1);d.roll=d.roll.clamp(0,(n-fits).max(0));
    for k in 0..fits.min(n-d.roll){let i=(k+d.roll) as usize;let y=top+k*row;let used=(0..4u8).any(|b|inside(&q,b).contains(&(i as i32)));let hot=matches!(d.hot,Some(Hit::Pivot(Part::Tick(j)|Part::Field(j))) if j==i);if hot{c.box_fill(x+8,y,w-16,row-1,t.hover,4);}
        if used{c.box_fill(x+15,y+5,14,14,t.accent,3);c.icon(x+15,y+5,14,14,0xe73e,9,0xffffff);}else{c.outline(x+15,y+5,14,14,3,t.muted);}c.text(x+37,y,w-70,row-1,&q.fields[i].name,13,t.ink,if used{600}else{400},DT_LEFT|DT_END_ELLIPSIS);if q.filtered(i){c.icon(x+w-34,y,18,row-1,0xe71c,10,t.accent);}d.hits.push((c.rect(x+8,y,w-16,row),part(Part::Field(i))));d.hits.push((c.rect(x+10,y,24,row),part(Part::Tick(i))));}
    if n>fits{let room=end-top;let size=(room*fits/n).max(18);let at=top+(room-size)*d.roll/(n-fits).max(1);c.box_fill(x+w-7,at,4,size,blend(t.ribbon,t.ink,30),2);}
    block(dc,f.w+f.px(12.0),c.rect(0,end+4,1,1).top,d.size.0-f.px(12.0),c.rect(0,end+4,1,1).top+1,t.line);let pull=if let Some(Drag::Field(g))=d.drag&&g.moved{Some(g)}else{None};let over=pull.and_then(|_|target(d));
    let (bw,bh)=((w-32)/2,(boxes-14)/2);for b in 0..4u8{let (bx,by)=(x+12+(b as i32%2)*(bw+8),end+12+(b as i32/2)*(bh+4));c.icon(bx,by,16,18,[0xe71c,0xe90d,0xe90e,0xe8ef][b as usize],10,t.muted);c.text(bx+18,by,bw-18,18,BOXES[b as usize],12,t.muted,600,DT_LEFT);let (cy,ch)=(by+20,bh-26);
        let aim=over.filter(|o|o.0==b);c.box_fill(bx,cy,bw,ch,if t.ink>0x808080{blend(t.ribbon,0x000000,18)}else{0xffffff},5);c.outline(bx,cy,bw,ch,5,if aim.is_some(){t.accent}else{t.edge});d.hits.push((c.rect(bx,cy-18,bw,ch+20),part(Part::Area(b))));
        let v=inside(&q,b);let size=if v.len() as i32*25+6>ch{((ch-6)/v.len().max(1) as i32).clamp(14,25)}else{25};for k in 0..v.len(){let y=cy+4+k as i32*size;if y+size-3>cy+ch{break;}let hot=d.hot==Some(part(Part::Chip(b,k)));c.box_fill(bx+4,y,bw-8,size-3,if hot{blend(t.ribbon,t.accent,40)}else{blend(t.ribbon,t.accent,22)},4);c.text(bx+10,y,bw-32,size-3,&chip(&q,b,k),12,t.ink,400,DT_LEFT|DT_END_ELLIPSIS);c.icon(bx+bw-24,y,16,size-3,0xe70d,7,t.muted);d.hits.push((c.rect(bx+4,y,bw-8,size-2),part(Part::Chip(b,k))));}
        if v.is_empty(){c.text(bx+6,cy,bw-12,ch,if pull.is_some(){"Drop here"}else{"Drag a field here"},11,t.muted,400,DT_CENTER|DT_END_ELLIPSIS);}if let Some((_,k))=aim{let y=cy+2+(k.min(v.len())) as i32*size;c.box_fill(bx+4,y,bw-8,2,t.accent,1);}}
    if let Some(g)=pull{let n=if let Some((3,i))=g.from{chip(&q,3,i)}else{title(&q,g.field)};let (mx,my)=(l(d.last.0),l(d.last.1));let tw=c.width(&n,12,600)+20;c.box_fill(mx+10,my+6,tw,24,t.accent,5);c.text(mx+10,my+6,tw,24,&n,12,0xffffff,600,DT_CENTER);}
}}
/// Box and place under the mouse while a field is pulled.
fn target(d:&Desk)->Option<(u8,usize)>{let (x,y)=d.last;let v:Vec<&(RECT,Hit)>=d.hits.iter().filter(|h|x>=h.0.left&&x<h.0.right&&y>=h.0.top&&y<h.0.bottom).collect();v.iter().rev().find_map(|h|match h.1{Hit::Pivot(Part::Chip(b,i))=>Some((b,i+(y>(h.0.top+h.0.bottom)/2) as usize)),Hit::Pivot(Part::Area(b))=>Some((b,usize::MAX)),_=>None})}
pub(super) unsafe fn pressed(hwnd:HWND,p:*mut State,h:Part,x:i32,y:i32){unsafe{
    if !settle(hwnd,p){return;}let s=&mut *p;let d=desk(s);let g=d.grid;SetFocus(g);let Some(q)=index(d).map(|i|d.b.now().pivots[i].clone()) else{return};match h{
        Part::Close=>{let _=act(hwnd,p,1);(*p).status="Pivot, Fields shows the panel again.".into();repaint(hwnd,&*p);}Part::Tick(f)=>toggle(hwnd,p,f),
        Part::Field(f)=>{d.drag=Some(Drag::Field(Pull{field:f as i32,from:None,start:(x,y),moved:false}));SetCapture(g);}Part::Chip(b,i)=>{if let Some(f)=inside(&q,b).get(i){d.drag=Some(Drag::Field(Pull{field:*f,from:Some((b,i)),start:(x,y),moved:false}));SetCapture(g);}}_=>{}}
}}
unsafe fn toggle(hwnd:HWND,p:*mut State,f:usize){unsafe{change(hwnd,p,"Fields",false,|q|{if (0..4u8).any(|k|inside(q,k).contains(&(f as i32))){drop_field(q,f as i32);while let Some(i)=q.data.iter().position(|d|d.field==f){take_out(q,3,i);}pivot::settle(q);}else{let k=if number_field(q,f)&&!dated(q,f)&&q.fields[f].group==Group::None{3}else{2};put(q,f as i32,k,usize::MAX,None);}Ok(())});}}
pub(super) unsafe fn dropped(hwnd:HWND,p:*mut State,g:Pull,x:i32,y:i32){unsafe{
    let d=desk(&mut *p);d.last=(x,y);if !g.moved{match g.from{None=>toggle(hwnd,p,g.field as usize),Some((b,i))=>if let Err(e)=chip_menu(hwnd,p,b,i){(*p).status=e;}}repaint(hwnd,&*p);return;}
    let to=target(d);match (to,g.from){(Some((b,i)),from)=>{change(hwnd,p,"Fields",false,|q|{put(q,g.field,b,i,from);Ok(())});}(None,Some((b,i)))=>{change(hwnd,p,"Remove field",false,|q|{take_out(q,b,i);Ok(())});}_=>repaint(hwnd,&*p)}
}}

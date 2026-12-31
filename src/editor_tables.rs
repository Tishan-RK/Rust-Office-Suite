//! Table commands. The table is read as a model, changed, and put back in one step
//! that can be undone.
use super::*;
use crate::{charts,docx::CellLook};
#[derive(Clone,Copy,PartialEq,Eq,Debug)]pub(super) enum Go{RowAbove,RowBelow,ColLeft,ColRight,RowDelete,ColDelete,TableDelete,Shade,Borders,Align,Even,Width,Merge,Split,Chart,Style,Sort,Formula,Text,Head}
pub(super) struct Place{pub start:usize,pub end:usize,nth:usize,cells:Vec<Vec<(usize,usize)>>,/// First and last selected row and column.
    pub area:(usize,usize,usize,usize)}
/// The table around the selection.
pub(super) fn locate(raw:&[u16],sel:Range)->Option<Place>{
    let (a,b)=(sel.min.max(0) as usize,(sel.max.max(sel.min) as usize).max(sel.min as usize+1));let mut i=0;let mut nth=0;
    while i<raw.len(){if raw[i]!=65529{i+=1;continue;}let start=i;let mut cells=vec![];while raw.get(i)==Some(&65529){let mut row=vec![];let mut from=i+2;let mut j=from;loop{match raw.get(j){Some(7)=>{row.push((from,j));from=j+1;},Some(65531)=>break,None|Some(65529)=>return None,_=>{}}j+=1;}cells.push(row);i=j+2;}
        if a>=start&&a<i{let mut area=(usize::MAX,usize::MAX,0,0);for (r,row) in cells.iter().enumerate(){for (c,(x,y)) in row.iter().enumerate(){if a<=*y&&b>*x{area=(area.0.min(r),area.1.min(c),area.2.max(r),area.3.max(c));}}}if area.0==usize::MAX{area=(0,0,0,0);}return Some(Place{start,end:i,nth,cells,area});}nth+=1;}None
}
/// Where the words of the next table begin, for the cursor after inserting it.
pub(super) fn first_cell(raw:&[u16],from:i32)->i32{(from.max(0) as usize..raw.len()).find(|i|raw[*i]==65529).map_or(from,|i|i as i32+2)}
fn bad(s:&str)->io::Error{io::Error::other(s)}
fn edges(r:&Row)->Vec<i32>{r.cells.iter().scan(0,|x,c|{*x+=c.width;Some(*x)}).collect()}
/// Columns are places across the table, so that rows with merged cells take part too.
pub(super) fn add_column(t:&mut Table,row:usize,col:usize,after:bool)->io::Result<()>{
    let cell=t.rows[row].cells.get(col).ok_or_else(||bad("Place the cursor in a table cell."))?;let total=t.rows.iter().map(|r|r.cells.iter().map(|c|c.width).sum::<i32>()).max().unwrap_or(0);if t.rows.iter().any(|r|r.cells.len()>=32){return Err(bad("A table can have up to 32 columns."));}
    let width=cell.width;let at=edges(&t.rows[row])[col]-if after{0}else{width};for r in &mut t.rows{let e=edges(r);let i=std::iter::once(0).chain(e.iter().copied()).enumerate().min_by_key(|v|(v.1-at).abs()).map_or(0,|v|v.0);let near=r.cells[if after{i.saturating_sub(1)}else{i.min(r.cells.len()-1)}].clone();
        let mut p=near.paragraphs[0].clone();p.runs.clear();p.page_break_before=false;r.cells.insert(i,Cell{width,look:CellLook{down:0,..near.look},paragraphs:vec![p]});for c in &mut r.cells{c.width=((c.width as i64*total as i64)/(total+width) as i64).max(240) as i32;}}std::result::Result::Ok(())
}
pub(super) fn delete_columns(t:&mut Table,row:usize,from:usize,to:usize)->io::Result<()>{
    let e=edges(&t.rows[row]);let (a,b)=(if from==0{0}else{e[from-1]},e[to]);let total=e.last().copied().unwrap_or(1).max(1);if b-a>=total-60{return Err(bad("These are all the columns. Use Delete table instead."));}
    for r in &mut t.rows{let mut x=0;let mut keep=vec![];for c in r.cells.drain(..){let (l,q)=(x,x+c.width);x=q;let lost=(q.min(b)-l.max(a)).max(0);if lost>=c.width-60{continue;}let mut c=c;c.width-=lost;keep.push(c);}if keep.is_empty(){return Err(bad("A row would be left without cells."));}r.cells=keep;for c in &mut r.cells{c.width=((c.width as i64*total as i64)/(total-(b-a)) as i64).max(240) as i32;}}std::result::Result::Ok(())
}
/// Join the cells of rows `r0..=r1` between two places across the table.
fn merge_span(t:&mut Table,r0:usize,r1:usize,want:(i32,i32))->io::Result<()>{
    let find=|r:&Row|{let e=edges(r);let c0=std::iter::once(0).chain(e.iter().copied()).position(|x|(x-want.0).abs()<=60)?;let c1=e.iter().position(|x|(x-want.1).abs()<=60)?;(c0<=c1).then_some((c0,c1))};
    let at:Vec<(usize,usize)>=(r0..=r1).map(|r|t.rows.get(r).and_then(|r|find(r))).collect::<Option<_>>().ok_or_else(||bad("These cells do not line up, so they cannot be merged."))?;if r0==r1&&at[0].0==at[0].1{return Err(bad("Select two or more cells first."));}
    let mut text=vec![];for (r,(c0,c1)) in (r0..=r1).zip(at){let row=&mut t.rows[r];for c in row.cells[c0..=c1].iter_mut(){let p=std::mem::replace(&mut c.paragraphs,vec![Paragraph::default()]);text.extend(p.into_iter().filter(|p|!p.runs.is_empty()));}let width=row.cells[c0..=c1].iter().map(|c|c.width).sum();row.cells.drain(c0+1..=c1);let c=&mut row.cells[c0];c.width=width;c.look.down=if r0==r1{0}else if r==r0{1}else{2};}
    let c0=find(&t.rows[r0]).map_or(0,|v|v.0);if text.is_empty(){text.push(Paragraph::default());}t.rows[r0].cells[c0].paragraphs=text;let look=t.rows[r0].cells[c0].look;for r in r0+1..=r1{if let Some((c,_))=find(&t.rows[r]){t.rows[r].cells[c].look=CellLook{down:2,..look};}}std::result::Result::Ok(())
}
/// How far down a cell reaches.
fn reach(t:&Table,r:usize,c:usize)->usize{if t.rows[r].cells[c].look.down==0{return r;}let x=edges(&t.rows[r])[c];(r+1..t.rows.len()).take_while(|q|{let e=edges(&t.rows[*q]);e.iter().position(|v|(v-x).abs()<=60).is_some_and(|i|t.rows[*q].cells[i].look.down==2)}).last().unwrap_or(r)}
/// 0 all selected cells, 1 each row, 2 each column, 3 with the cell on the right, 4 with the cell below.
pub(super) fn merge(t:&mut Table,(r0,c0,r1,c1):(usize,usize,usize,usize),how:usize)->io::Result<()>{
    let cell=|t:&Table,r:usize,c:usize|{let e=edges(&t.rows[r]);(if c==0{0}else{e[c-1]},e[c.min(e.len()-1)])};
    match how{0=>{let a=(cell(t,r0,c0).0,cell(t,r0,c1).1);merge_span(t,r0,r1,a)},1=>{for r in r0..=r1{let n=t.rows[r].cells.len()-1;if n>0{let a=(cell(t,r,c0).0,cell(t,r,c1.min(n)).1);merge_span(t,r,r,a)?;}}std::result::Result::Ok(())},2=>{for c in c0..=c1.min(t.rows[r0].cells.len()-1){let a=cell(t,r0,c);merge_span(t,r0,r1,a)?;}std::result::Result::Ok(())},
        3=>{if c0+1>=t.rows[r0].cells.len(){return Err(bad("There is no cell on the right."));}let a=(cell(t,r0,c0).0,cell(t,r0,c0+1).1);let to=reach(t,r0,c0);merge_span(t,r0,to,a)},_=>{let to=reach(t,r0,c0)+1;if to>=t.rows.len(){return Err(bad("There is no cell below."));}let a=cell(t,r0,c0);let x=edges(&t.rows[to]).iter().position(|v|(v-a.1).abs()<=60);let to=x.map_or(to,|i|reach(t,to,i));merge_span(t,r0,to,a)}}
}
pub(super) fn split(t:&mut Table,row:usize,col:usize,parts:usize)->io::Result<()>{
    let look=t.rows[row].cells[col].look;if look.down>0{let x=if col==0{0}else{edges(&t.rows[row])[col-1]};let mut r=row;while r>0&&t.rows[r].cells.iter().zip(std::iter::once(0).chain(edges(&t.rows[r]))).any(|(c,e)|c.look.down==2&&(e-x).abs()<60){r-=1;}
        let mut first=true;while r<t.rows.len(){let e=edges(&t.rows[r]);let Some(i)=std::iter::once(0).chain(e).position(|e|(e-x).abs()<60).filter(|i|*i<t.rows[r].cells.len()) else{break};let c=&mut t.rows[r].cells[i];if !first&&c.look.down!=2{break;}c.look.down=0;first=false;r+=1;}return std::result::Result::Ok(());}
    if t.rows[row].cells.len()+parts>33||t.rows[row].cells[col].width/(parts as i32)<240{return Err(bad("The cell is too narrow to split."));}
    let r=&mut t.rows[row];let w=r.cells[col].width;let mut p=r.cells[col].paragraphs[0].clone();p.runs.clear();r.cells[col].width=w-w/parts as i32*(parts as i32-1);for _ in 1..parts{r.cells.insert(col+1,Cell{width:w/parts as i32,look,paragraphs:vec![p.clone()]});}std::result::Result::Ok(())
}
/// The table as the text control holds it now.
pub(super) unsafe fn current(edit:HWND)->io::Result<(Place,Table)>{unsafe{let raw=raw_units(edit)?;let p=locate(&raw,selection(edit)).ok_or_else(||bad("Place the cursor in a table."))?;let t=extract(edit)?.tables.get(p.nth).cloned().ok_or_else(||bad("The table could not be read."))?;std::result::Result::Ok((p,t))}}
pub(super) unsafe fn rebuild(s:&mut State,f:impl FnOnce(&mut Table,(usize,usize,usize,usize))->io::Result<(usize,usize)>)->io::Result<()>{unsafe{
    let edit=s.edit;let old=selection(edit);let (p,mut t)=current(edit)?;let before=t.clone();let (row,col)=f(&mut t,p.area)?;if t==before{return std::result::Result::Ok(());}t.at=0;let words=|t:&Table|t.rows.iter().map(|r|r.cells.iter().map(|c|c.paragraphs.iter().map(|p|p.runs.iter().map(|r|r.text.as_str()).collect::<String>()).collect::<Vec<_>>()).collect::<Vec<_>>()).collect::<Vec<_>>();
    let d=Document{paragraphs:vec![],tables:vec![t.clone()],..Document::default()};s.view.changing+=1;select_range(edit,p.start as i32,p.end as i32);let done=insert_doc(edit,&d).and_then(|_|extract(edit)).and_then(|d|d.tables.get(p.nth).filter(|n|words(n)==words(&t)).map(|_|()).ok_or_else(||bad("The table could not be changed.")));
    if let Err(e)=done{send(edit,EM_UNDO,0,0);select_range(edit,old.min,old.max);s.view.changing-=1;return Err(e);}
    if let Some(q)=raw_units(edit).ok().and_then(|raw|locate(&raw,Range{min:p.start as i32+2,max:p.start as i32+2})){let row=row.min(q.cells.len()-1);let at=q.cells[row][col.min(q.cells[row].len()-1)].0 as i32;select_range(edit,at,at);}s.view.changing-=1;s.dirty=true;std::result::Result::Ok(())
}}
pub(super) unsafe fn act(hwnd:HWND,p:*mut State,go:Go){unsafe{
    let cmd=Cmd::Grid(go);let edit=(*p).edit;let pop=|list:&[&str]|dropdown::simple(hwnd,list,None,Some(cmd));let each=|t:&mut Table,a:(usize,usize,usize,usize),f:&dyn Fn(&mut Cell,(usize,usize))|{for r in a.0..=a.2{for c in 0..t.rows[r].cells.len(){if c>=a.1&&c<=a.3{f(&mut t.rows[r].cells[c],(r,c));}}}};
    let done=match go{
        Go::RowAbove|Go::RowBelow=>rebuild(&mut *p,|t,a|{if t.rows.len()>=200{return Err(bad("A table can have up to 200 rows."));}let (from,at)=if go==Go::RowAbove{(a.0,a.0)}else{(a.2,a.2+1)};let mut r=t.rows[from].clone();let next:Vec<u8>=t.rows.get(at).map(|r|r.cells.iter().map(|c|c.look.down).collect()).unwrap_or_default();for (i,c) in r.cells.iter_mut().enumerate(){let mut q=c.paragraphs[0].clone();for r in &mut q.runs{r.text.clear();}q.runs.clear();q.page_break_before=false;c.paragraphs=vec![q];c.look.down=if next.get(i)==Some(&2){2}else{0};}t.rows.insert(at,r);std::result::Result::Ok((at,a.1))}),
        Go::ColLeft|Go::ColRight=>rebuild(&mut *p,|t,a|{let after=go==Go::ColRight;let c=if after{a.3}else{a.1};add_column(t,a.0,c,after)?;std::result::Result::Ok((a.0,c+after as usize))}),
        Go::RowDelete=>{let all=current(edit).is_ok_and(|(q,t)|q.area.2-q.area.0+1>=t.rows.len());if all{delete(&mut *p)}else{rebuild(&mut *p,|t,a|{let gone:Vec<Row>=t.rows.drain(a.0..=a.2).collect();if let Some(r)=t.rows.get_mut(a.0){for (i,c) in r.cells.iter_mut().enumerate(){if c.look.down==2&&gone[0].cells.get(i).is_some_and(|g|g.look.down!=2){c.look.down=1;}}}std::result::Result::Ok((a.0.min(t.rows.len()-1),a.1))})}},
        Go::ColDelete=>rebuild(&mut *p,|t,a|{delete_columns(t,a.0,a.1,a.3)?;std::result::Result::Ok((a.0,a.1.saturating_sub(1)))}),Go::TableDelete=>delete(&mut *p),
        Go::Shade=>{let now=current(edit).ok().and_then(|(q,t)|t.rows[q.area.0].cells[q.area.1].look.fill);match dropdown::tint(hwnd,cmd,"No colour",now,&["Whole table","Every second row","Heading row"]){None=>return,Some(dropdown::Tint::None)=>rebuild(&mut *p,|t,a|{each(t,a,&|c,_|c.look.fill=None);std::result::Result::Ok((a.0,a.1))}),Some(dropdown::Tint::Color(k))=>rebuild(&mut *p,|t,a|{each(t,a,&|c,_|c.look.fill=Some(k));std::result::Result::Ok((a.0,a.1))}),
            Some(dropdown::Tint::Extra(n))=>{let k=match dropdown::tint(hwnd,cmd,"No colour",None,&[]){Some(dropdown::Tint::Color(k))=>Some(k),Some(_)=>None,None=>return};rebuild(&mut *p,|t,a|{for (r,row) in t.rows.iter_mut().enumerate(){for c in &mut row.cells{match n{0=>c.look.fill=k,1=>if r%2==1{c.look.fill=k;},_=>if r==0{c.look.fill=k;}}}}std::result::Result::Ok((a.0,a.1))})}}},
        Go::Borders=>{let Some(n)=pop(&["All borders","No borders","Outside borders only","Lines between rows only","Line below","Line above","Whole table: all borders","Whole table: no borders","Whole table: lines between rows"]) else{return};rebuild(&mut *p,|t,a|{let a2=if n>=6{(0,0,t.rows.len()-1,31)}else{a};let last=t.rows.iter().map(|r|r.cells.len()-1).collect::<Vec<_>>();
            for r in a2.0..=a2.2{let end=last[r].min(a2.3);for c in a2.1..=end{let e=&mut t.rows[r].cells[c].look.edges;let (top,left,bottom,right)=(r==a2.0,c==a2.1,r==a2.2,c==end);*e=match n{0|6=>15,1|7=>0,2=>top as u8|(left as u8)<<1|(bottom as u8)<<2|(right as u8)<<3,3|8=>(!top) as u8|((!bottom) as u8)<<2,4=>if bottom{*e|4}else{*e},_=>if top{*e|1}else{*e}};}}
            // Neighbours share an edge, so both sides have to agree.
            if n!=4&&n!=5{for r in a2.0..=a2.2{for c in a2.1..=last[r].min(a2.3){let e=t.rows[r].cells[c].look.edges;let set=|t:&mut Table,r:usize,c:usize,bit:u8,on:bool|if let Some(q)=t.rows.get_mut(r).and_then(|r|r.cells.get_mut(c)){if on{q.look.edges|=bit;}else{q.look.edges&=!bit;}};if r==a2.0&&r>0{set(t,r-1,c,4,e&1!=0);}if r==a2.2{set(t,r+1,c,1,e&4!=0);}if c==a2.1&&c>0{set(t,r,c-1,8,e&2!=0);}if c==last[r].min(a2.3){set(t,r,c+1,2,e&8!=0);}}}}
            else{let (r,bit)=if n==4{(a2.2+1,1)}else{(a2.0.wrapping_sub(1),4)};for c in a2.1..=a2.3{if let Some(q)=t.rows.get_mut(r).and_then(|r|r.cells.get_mut(c)){q.look.edges|=bit;}}}
            std::result::Result::Ok((a.0,a.1))})},
        Go::Align=>{let Some(n)=pop(&["Top","Middle","Bottom","Whole table: middle"]) else{return};rebuild(&mut *p,|t,a|{let area=if n==3{(0,0,t.rows.len()-1,31)}else{a};each(t,area,&|c,_|c.look.valign=if n==3{1}else{n as u8});std::result::Result::Ok((a.0,a.1))})},
        Go::Even=>rebuild(&mut *p,|t,a|{for r in &mut t.rows{let sum:i32=r.cells.iter().map(|c|c.width).sum();let n=r.cells.len() as i32;for (i,c) in r.cells.iter_mut().enumerate(){c.width=sum/n+((i as i32)<sum%n) as i32;}}std::result::Result::Ok((a.0,a.1))}),
        Go::Width=>{let std::result::Result::Ok((q,t))=current(edit) else{(*p).status="Place the cursor in a table cell.".into();return};let cm=|v:i32|format!("{:.2}",v as f64*2.54/1440.0);let now=t.rows[q.area.0].cells[q.area.1].width;let total:i32=t.rows[0].cells.iter().map(|c|c.width).sum();
            let Some(v)=forms::ask(hwnd,"Table widths","Centimetres.",&[forms::Field::Line("This column",cm(now)),forms::Field::Line("Whole table",cm(total))]) else{return};let num=|t:&str|t.trim().trim_end_matches("cm").trim().replace(',',".").parse::<f64>().ok().map(|v|(v*1440.0/2.54).round() as i32).filter(|v|(240..=24000).contains(v));let (Some(w),Some(all))=(num(&v[0]),num(&v[1])) else{(*p).status="Enter widths between 0.5 and 42 cm.".into();return};let (cw,ct)=(v[0]!=cm(now),v[1]!=cm(total));
            rebuild(&mut *p,|t,a|{if cw{let e=edges(&t.rows[a.0])[a.1];for r in &mut t.rows{let x=edges(r);if let Some(i)=x.iter().position(|x|(x-e).abs()<60){r.cells[i].width=(r.cells[i].width+w-now).max(240);}}}if ct{for r in &mut t.rows{let sum:i32=r.cells.iter().map(|c|c.width).sum();for c in &mut r.cells{c.width=((c.width as i64*all as i64)/sum.max(1) as i64).max(240) as i32;}}}std::result::Result::Ok((a.0,a.1))})},
        Go::Merge=>{let std::result::Result::Ok((q,_))=current(edit) else{(*p).status="Place the cursor in a table cell.".into();return};let a=q.area;
            let how=if a.0==a.2&&a.1==a.3{pop(&["With the cell on the right","With the cell below"]).map(|n|n+3)}else if a.0==a.2{Some(0)}else{pop(&["All selected cells into one","Each selected row into one cell","Each selected column into one cell"])};let Some(how)=how else{return};rebuild(&mut *p,|t,a|{merge(t,a,how)?;std::result::Result::Ok((a.0,a.1))})},
        Go::Split=>{let merged=current(edit).is_ok_and(|(q,t)|t.rows[q.area.0].cells[q.area.1].look.down>0);let n=if merged{2}else{match pop(&["Into 2 cells","Into 3 cells","Into 4 cells"]){Some(n)=>n+2,None=>return}};rebuild(&mut *p,|t,a|{split(t,a.0,a.1,n)?;std::result::Result::Ok((a.0,a.1))})},
        Go::Head=>rebuild(&mut *p,|t,a|{let on=!t.rows[0].head;for (i,r) in t.rows.iter_mut().enumerate(){r.head=on&&i<=a.2;}std::result::Result::Ok((a.0,a.1))}),
        Go::Style=>{let Some(n)=dropdown::table_looks(hwnd,cmd) else{return};rebuild(&mut *p,|t,a|{style(t,n);std::result::Result::Ok((a.0,a.1))})},
        Go::Sort=>{let Some(n)=pop(&["A to Z, keep the heading row","Z to A, keep the heading row","A to Z, all rows","Z to A, all rows"]) else{return};sort(&mut *p,n%2==1,n<2);return;},
        Go::Formula=>{let std::result::Result::Ok((q,t))=current(edit) else{(*p).status="Place the cursor in a table cell.".into();return};let at=(q.area.0,q.area.1);let above=at.0>0&&t.rows[at.0-1].cells.get(at.1).is_some_and(|c|charts::number(&words_in(c)).is_some());
            let Some(v)=forms::ask(hwnd,"Formula","SUM, AVERAGE, COUNT, MIN, MAX or PRODUCT of ABOVE, LEFT or A1:B3.\nCells can be used directly, for example =A2*B2. Leave the decimals empty for automatic.",&[forms::Field::Line("Formula",if above||at.1==0{"=SUM(ABOVE)"}else{"=SUM(LEFT)"}.into()),forms::Field::Line("Decimals",String::new())]) else{return};
            let n=v[1].trim();let code=if n.is_empty(){std::result::Result::Ok(fields::code_of(&v[0],None))}else{n.parse::<usize>().ok().filter(|n|*n<=10).map(|n|fields::code_of(&v[0],Some(n))).ok_or_else(||bad("Decimals can be 0 to 10."))};
            match code.and_then(|c|fields::result(&t,at,&c).map(|t|(c,t))){std::result::Result::Ok((code,text))=>rebuild(&mut *p,|t,_|{let c=&mut t.rows[at.0].cells[at.1];let mut q=c.paragraphs[0].clone();let mut st=q.runs.first().map(|r|r.style.clone());if st.is_none()&&at.0>0{st=t.rows[at.0-1].cells.get(at.1).and_then(|c|c.paragraphs[0].runs.first()).map(|r|r.style.clone());}let mut st=st.unwrap_or_default();st.image=None;st.link=None;st.field=Some(std::sync::Arc::new(docx::Field{kind:docx::FieldKind::Formula,title:String::new(),code,items:vec![],id:fields::next_id(),hint:false}));q.runs=vec![docx::Run{text,style:st}];t.rows[at.0].cells[at.1].paragraphs=vec![q];std::result::Result::Ok(at)}),Err(e)=>Err(e)}},
        Go::Text=>{let Some(n)=pop(&["Tabs between cells","Commas between cells","Each cell in its own paragraph"]) else{return};to_text(&mut *p,n)},
        Go::Chart=>{things::new_chart(hwnd,p);return;}
    };
    (*p).status=match done{std::result::Result::Ok(())=>{fields::recalc(&mut *p);if go==Go::Head{if current((*p).edit).is_ok_and(|v|v.1.rows[0].head){"The rows down to the cursor are repeated on every page."}else{"Heading rows are not repeated."}.into()}else{String::new()}},Err(e)=>e.to_string()};
}}
/// The rows as paragraphs, with the look of the words kept.
unsafe fn to_text(s:&mut State,how:usize)->io::Result<()>{unsafe{
    let edit=s.edit;let old=selection(edit);let before=raw_units(edit)?;let (p,t)=current(edit)?;let count=extract(edit)?.paragraphs.len();let mut list=vec![];
    for row in &t.rows{let mut line:Option<Paragraph>=None;for c in row.cells.iter().filter(|c|c.look.down!=2||how<2){if how==2{list.extend(c.paragraphs.iter().filter(|p|!p.runs.is_empty()).cloned());continue;}
            let gap=|q:&mut Paragraph,t:&str|{let mut style=q.runs.last().map(|r|r.style.clone()).unwrap_or_default();style.image=None;style.link=None;q.runs.push(docx::Run{text:t.into(),style});};
            for (i,p) in c.paragraphs.iter().enumerate(){match &mut line{None=>line=Some(p.clone()),Some(q)=>{gap(q,if i>0{" "}else if how==1{", "}else{"\t"});q.runs.extend(p.runs.iter().cloned());}}}}list.extend(line);}
    if list.is_empty(){list.push(Paragraph::default());}for q in &mut list{q.page_break_before=false;}let words=|v:&[Paragraph]|v.iter().map(|p|p.runs.iter().map(|r|r.text.as_str()).collect::<String>()).collect::<Vec<_>>();let want=words(&list);let n=list.len();
    s.view.changing+=1;select_range(edit,p.start as i32,p.end as i32);let doc=Document{paragraphs:list,..Document::default()};
    let done=insert_doc(edit,&doc).and_then(|_|{let mut now=extract(edit)?;let at=selection(edit).max;
        if now.paragraphs.len()+1==count+n{send(edit,0xc2,1,wide("\r").as_ptr() as isize);now=extract(edit)?;}else if now.paragraphs.len()==count+n+1{select_range(edit,at,at+1);send(edit,0xc2,1,wide("").as_ptr() as isize);now=extract(edit)?;}
        let got=words(&now.paragraphs);if got.len()==count+n&&got.windows(n).any(|w|w==want){std::result::Result::Ok(())}else{Err(bad("This table cannot be turned into text."))}});
    if let Err(e)=done{for _ in 0..3{if raw_units(edit)?==before{break;}send(edit,EM_UNDO,0,0);}select_range(edit,old.min,old.max);s.view.changing-=1;return Err(e);}
    select_range(edit,p.start as i32,p.start as i32);s.view.changing-=1;s.dirty=true;std::result::Result::Ok(())
}}
fn words_in(c:&Cell)->String{c.paragraphs.iter().map(|p|p.runs.iter().map(|r|r.text.as_str()).collect::<String>()).collect::<Vec<_>>().join(" ")}
/// Order the rows by the column with the cursor. The look of the rows stays in place.
pub(super) unsafe fn sort(s:&mut State,down:bool,heading:bool){unsafe{
    let r=rebuild(s,|t,a|{sort_rows(t,a.1,down,heading)?;std::result::Result::Ok((0,a.1))});s.status=match r{std::result::Result::Ok(())=>String::new(),Err(e)=>e.to_string()};
}}
fn sort_rows(t:&mut Table,col:usize,down:bool,heading:bool)->io::Result<()>{
    let from=heading as usize;if t.rows.len()<from+2{return Err(bad("There are not enough rows to sort."));}let n=t.rows[from].cells.len();if t.rows[from..].iter().any(|r|r.cells.len()!=n||r.cells.iter().any(|c|c.look.down!=0)){return Err(bad("A table with merged cells cannot be sorted."));}let col=col.min(n-1);
    let mut v:Vec<Vec<Vec<Paragraph>>>=t.rows[from..].iter_mut().map(|r|r.cells.iter_mut().map(|c|std::mem::take(&mut c.paragraphs)).collect()).collect();words::sorted(&mut v,down,|r|r[col].iter().map(|p|p.runs.iter().map(|r|r.text.as_str()).collect::<String>()).collect::<Vec<_>>().join(" "));for (r,v) in t.rows[from..].iter_mut().zip(v){for (c,p) in r.cells.iter_mut().zip(v){c.paragraphs=p;}}std::result::Result::Ok(())
}
/// Ready-made looks: three plain ones, then three kinds in six colours.
#[cfg(test)]pub(super) const STYLES:usize=21;
pub(super) const STYLE_COLORS:[(&str,u32);6]=[("Grey",0x595f69),("Blue",0x2f6fd0),("Orange",0xc55a11),("Green",0x4f8138),("Purple",0x7040a0),("Teal",0x1f7a8c)];
pub(super) struct Look{pub head:Option<u32>,pub ink:u32,pub band:Option<u32>,/// 0 none, 1 all, 2 between rows, 3 under the heading, 4 heading and end.
    pub lines:u8,pub bold:bool}
pub(super) fn look(n:usize)->Look{match n{0=>Look{head:None,ink:0,band:None,lines:1,bold:false},1=>Look{head:None,ink:0,band:None,lines:0,bold:false},2=>Look{head:None,ink:0,band:None,lines:2,bold:true},_=>{let c=STYLE_COLORS[(n-3)%6].1;let soft=blend(c,WHITE,86);match (n-3)/6{0=>Look{head:Some(c),ink:WHITE,band:Some(soft),lines:0,bold:true},1=>Look{head:Some(c),ink:WHITE,band:None,lines:1,bold:true},_=>Look{head:None,ink:c,band:Some(soft),lines:4,bold:true}}}}}
fn style(t:&mut Table,n:usize){let k=look(n);let last=t.rows.len()-1;for (r,row) in t.rows.iter_mut().enumerate(){let end=row.cells.len()-1;for (i,c) in row.cells.iter_mut().enumerate(){
    c.look.fill=if r==0{k.head}else if r%2==0{None}else{k.band};let _=(i,end);c.look.edges=match k.lines{0=>0,1=>15,2=>((r>0) as u8)|((r<last) as u8)<<2,_=>if r==0{5}else{((r==1) as u8)|((r==last) as u8)<<2}};
    for p in &mut c.paragraphs{for q in &mut p.runs{if r==0{q.style.bold=k.bold;q.style.color=k.ink;}else if q.style.color==WHITE{q.style.color=0;}}}}}}

// ---- formulas
#[cfg(test)]fn shown(x:f64,decimals:Option<usize>)->io::Result<String>{if !x.is_finite(){return Err(bad("The formula has no result."));}std::result::Result::Ok(match decimals{Some(n)=>format!("{x:.n$}"),None=>{let t=format!("{x:.6}");let t=t.trim_end_matches('0').trim_end_matches('.');if t=="-0"{"0".into()}else{t.to_owned()}}})}
struct Sum<'a>{t:&'a Table,at:(usize,usize),s:Vec<char>,i:usize,depth:usize}
impl Place{/// Number of the table in the document.
    pub fn number(&self)->usize{self.nth}}
impl Sum<'_>{
    fn eat(&mut self,c:char)->bool{while self.s.get(self.i)==Some(&' '){self.i+=1;}if self.s.get(self.i)==Some(&c){self.i+=1;true}else{false}}
    fn value(&self,r:usize,c:usize)->io::Result<Option<f64>>{let cell=self.t.rows.get(r).and_then(|r|r.cells.get(c)).ok_or_else(||bad("The formula names a cell that is not in the table."))?;if (r,c)==self.at{return Err(bad("The formula uses its own cell."));}std::result::Result::Ok(charts::number(&words_in(cell)))}
    fn word(&mut self)->String{self.eat('\0');let mut w=String::new();while let Some(c)=self.s.get(self.i).filter(|c|c.is_ascii_alphanumeric()){w.push(c.to_ascii_uppercase());self.i+=1;}w}
    fn place(w:&str)->Option<(usize,usize)>{let n=w.find(|c:char|c.is_ascii_digit())?;if n==0||n>1{return None;}Some((w[n..].parse::<usize>().ok()?.checked_sub(1)?,(w.as_bytes()[0]-b'A') as usize))}
    fn list(&mut self)->io::Result<Vec<f64>>{
        let mut v=vec![];loop{let start=self.i;let w=self.word();let (r,c)=self.at;let cells:Vec<(usize,usize)>=match w.as_str(){"ABOVE"=>(0..r).rev().map(|q|(q,c)).collect(),"BELOW"=>(r+1..self.t.rows.len()).map(|q|(q,c)).collect(),"LEFT"=>(0..c).rev().map(|q|(r,q)).collect(),"RIGHT"=>(c+1..self.t.rows[r].cells.len()).map(|q|(r,q)).collect(),
            _=>if let Some(a)=Self::place(&w)&&self.eat(':'){let e=self.word();let b=Self::place(&e).ok_or_else(||bad("A range looks like A1:B3."))?;if a.0.max(b.0)>=self.t.rows.len(){return Err(bad("The formula names a cell that is not in the table."));}(a.0.min(b.0)..=a.0.max(b.0)).flat_map(|r|(a.1.min(b.1)..=a.1.max(b.1)).map(move |c|(r,c))).filter(|(r,c)|*c<self.t.rows[*r].cells.len()).collect()}else{self.i=start;v.push(self.add()?);vec![]}};
            // As in other programs, a run of numbers ends at the first text once numbers were found.
            let side=matches!(w.as_str(),"ABOVE"|"BELOW"|"LEFT"|"RIGHT");let mut seen=false;for (r,c) in cells{if c>=self.t.rows[r].cells.len(){continue;}match self.value(r,c)?{Some(x)=>{v.push(x);seen=true;},None if side&&seen&&!words_in(&self.t.rows[r].cells[c]).trim().is_empty()=>break,None=>{}}}
            if !self.eat(',')&&!self.eat(';'){break;}}
        std::result::Result::Ok(v)
    }
    fn atom(&mut self)->io::Result<f64>{
        self.depth+=1;if self.depth>60{return Err(bad("The formula is too long."));}let r=(||{if self.eat('-'){return std::result::Result::Ok(-self.atom()?);}if self.eat('('){let v=self.add()?;return if self.eat(')'){std::result::Result::Ok(v)}else{Err(bad("A bracket is missing."))};}
        self.eat('\0');let from=self.i;while self.s.get(self.i).is_some_and(|c|c.is_ascii_digit()||*c=='.'){self.i+=1;}if self.i>from{let v:String=self.s[from..self.i].iter().collect();let mut v=v.parse::<f64>().map_err(|_|bad("A number cannot be read."))?;if self.eat('%'){v/=100.0;}return std::result::Result::Ok(v);}
        let w=self.word();if let Some((r,c))=Self::place(&w){return std::result::Result::Ok(self.value(r,c)?.unwrap_or(0.0));}if !matches!(w.as_str(),"SUM"|"AVERAGE"|"COUNT"|"MIN"|"MAX"|"PRODUCT"){return Err(bad("Use SUM, AVERAGE, COUNT, MIN, MAX, PRODUCT, numbers or cells such as A1."));}
        if !self.eat('('){return Err(bad("A bracket is missing."));}let v=self.list()?;if !self.eat(')'){return Err(bad("A bracket is missing."));}if v.is_empty()&&!matches!(w.as_str(),"SUM"|"COUNT"){return Err(bad("There are no numbers there."));}
        std::result::Result::Ok(match w.as_str(){"SUM"=>v.iter().sum(),"AVERAGE"=>v.iter().sum::<f64>()/v.len() as f64,"COUNT"=>v.len() as f64,"MIN"=>v.iter().copied().fold(f64::MAX,f64::min),"MAX"=>v.iter().copied().fold(f64::MIN,f64::max),_=>v.iter().product()})})();self.depth-=1;r
    }
    fn times(&mut self)->io::Result<f64>{let mut v=self.atom()?;loop{if self.eat('*'){v*=self.atom()?;}else if self.eat('/'){let d=self.atom()?;if d==0.0{return Err(bad("The formula divides by zero."));}v/=d;}else{return std::result::Result::Ok(v);}}}
    fn add(&mut self)->io::Result<f64>{let mut v=self.times()?;loop{if self.eat('+'){v+=self.times()?;}else if self.eat('-'){v-=self.times()?;}else{return std::result::Result::Ok(v);}}}
}
pub(super) fn formula(t:&Table,at:(usize,usize),text:&str)->io::Result<f64>{let mut p=Sum{t,at,s:text.trim().trim_start_matches('=').chars().take(500).collect(),i:0,depth:0};let v=p.add()?;p.eat('\0');if p.i<p.s.len(){return Err(bad("The end of the formula cannot be read."));}std::result::Result::Ok(v)}
#[cfg(test)]mod more_tests{use super::*;
fn table(rows:&[&[&str]])->Table{let mut t=Table::blank(0,rows.len(),rows[0].len(),6000);for (r,v) in rows.iter().enumerate(){for (c,x) in v.iter().enumerate(){t.rows[r].cells[c].paragraphs=Document::from_text(x).paragraphs;}}t}
fn column(t:&Table,c:usize)->Vec<String>{t.rows.iter().map(|r|words_in(&r.cells[c])).collect()}
#[test]fn new_tables_are_plain(){unsafe{
    for (text,at) in [("",0),("Before\n\nAfter",7),("Before",3),("Before\n",7)]{for n in [1u8,3]{let h=create(null_mut(),false,None,false);let p=tabs::state(h);let s=&mut *p;blank(s);load_document(s.edit,&Document::from_text(text)).unwrap();select_range(s.edit,at,at);insert_table(s.edit,n,n+1,9000).unwrap();
        let d=extract(s.edit).unwrap();assert_eq!(d.tables.len(),1);let t=&d.tables[0];assert_eq!((t.rows.len(),t.rows[0].cells.len()),(n as usize,n as usize+1));for c in t.rows.iter().flat_map(|r|&r.cells){assert_eq!(c.look,CellLook::default(),"{text:?}: no colour, all lines");}
        let words=d.paragraphs.iter().map(|p|p.runs.iter().map(|r|r.text.as_str()).collect::<String>()).collect::<String>();assert_eq!(words,text.replace('\n',""));let raw=raw_units(s.edit).unwrap();let c=first_cell(&raw,at);select_range(s.edit,c,c);let (q,_)=current(s.edit).unwrap();assert_eq!((q.area.0,q.area.1),(0,0));s.dirty=false;DestroyWindow(h);}}
}}
#[test]fn a_table_becomes_text(){unsafe{
    for (how,want) in [(0,"Before\nA\tB\nC\tD\nAfter"),(1,"Before\nA, B\nC, D\nAfter"),(2,"Before\nA\nB\nC\nD\nAfter")]{for tail in [true,false]{
        let h=create(null_mut(),false,None,false);let p=tabs::state(h);let s=&mut *p;blank(s);let mut d=Document::from_text(if tail{"Before\nAfter"}else{"Before"});let mut t=table(&[&["A","B"],&["C","D"]]);t.at=1;t.rows[0].cells[1].paragraphs[0].runs[0].style.bold=true;d.tables.push(t);load_document(s.edit,&d).unwrap();
        let raw=raw_units(s.edit).unwrap();let at=raw.iter().position(|u|*u==65529).unwrap() as i32+2;select_range(s.edit,at,at);to_text(s,how).unwrap();let now=extract(s.edit).unwrap();assert!(now.tables.is_empty());
        let text=now.paragraphs.iter().map(|p|p.runs.iter().map(|r|r.text.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n");let want=if tail{want.to_owned()}else{want.replace("\nAfter","")};assert_eq!(text.trim_end(),want,"{how} {tail}");
        assert!(now.paragraphs.iter().flat_map(|p|&p.runs).any(|r|r.text.contains('B')&&r.text!="Before"&&r.style.bold),"bold is kept");s.dirty=false;DestroyWindow(h);
    }}
}}
#[test]fn formulas(){let t=table(&[&["Item","Price","Count"],&["Pen","1.50","4"],&["Ink","$12","2"],&["Total","","" ]]);let f=|s:&str,at|formula(&t,at,s);
    assert_eq!(f("=SUM(ABOVE)",(3,1)).unwrap(),13.5);assert_eq!(f("average(above)",(3,2)).unwrap(),3.0);assert_eq!(f("=B2*C2+B3*C3",(3,1)).unwrap(),30.0);assert_eq!(f("=MAX(B2:C3)-MIN(B2:C3)",(3,0)).unwrap(),10.5);assert_eq!(f("=(1+2)*3/4",(0,0)).unwrap(),2.25);assert_eq!(f("=COUNT(LEFT)",(1,2)).unwrap(),1.0);assert_eq!(f("=200*15%",(0,0)).unwrap(),30.0);
    for s in ["=SUM(ABOVE","=Z9","=1/0","=B4","=FOO(1)","=1+","=1 2","=MIN(RIGHT)"]{assert!(f(s,(3,1)).is_err(),"{s}");}assert_eq!(shown(13.5,Some(2)).unwrap(),"13.50");assert_eq!(shown(0.1+0.2,None).unwrap(),"0.3");assert_eq!(shown(1200.0,None).unwrap(),"1200");}
#[test]fn styles_sort_and_formula_in_the_editor(){unsafe{
    let h=create(null_mut(),false,None,false);let s=&mut *tabs::state(h);let d=Document{paragraphs:vec![Paragraph::default(),Paragraph::default()],tables:vec![Table{at:1,..table(&[&["Name","Qty"],&["pens","12"],&["Ink","3"],&["Rubber","100"]])}],..Document::default()};load_document(s.edit,&d).unwrap();
    let raw=raw_units(s.edit).unwrap();let at=raw.iter().position(|u|*u==65529).unwrap() as i32+2;let to=|s:&State,r:usize,c:usize|{let raw=raw_units(s.edit).unwrap();let q=locate(&raw,Range{min:at,max:at}).unwrap();let x=q.cells[r][c].0 as i32;select_range(s.edit,x,x);};
    to(s,1,1);sort(s,false,true);assert_eq!(column(&current(s.edit).unwrap().1,0),["Name","Ink","pens","Rubber"],"{}",s.status);to(s,1,0);sort(s,true,true);assert_eq!(column(&current(s.edit).unwrap().1,0),["Name","Rubber","pens","Ink"]);
    for n in 0..STYLES{to(s,1,0);rebuild(s,|t,a|{style(t,n);std::result::Result::Ok((a.0,a.1))}).unwrap();let t=current(s.edit).unwrap().1;let k=look(n);assert_eq!(t.rows[0].cells[0].look.fill,k.head,"look {n}");assert_eq!(t.rows[1].cells[1].look.fill,k.band,"look {n}");assert_eq!(t.rows[1].cells[1].look.edges,match k.lines{0=>0,1=>15,2=>5,_=>1},"look {n}");assert_eq!(t.rows[0].cells[0].paragraphs[0].runs[0].style.color,k.ink,"look {n}");assert_eq!(t.rows[1].cells[0].paragraphs[0].runs[0].style.color,0);}
    s.dirty=false;DestroyWindow(h);
}}
}
unsafe fn delete(s:&mut State)->io::Result<()>{unsafe{let raw=raw_units(s.edit)?;let p=locate(&raw,selection(s.edit)).ok_or_else(||bad("Place the cursor in a table."))?;select_range(s.edit,p.start as i32,p.end as i32);send(s.edit,0xc2,1,wide("").as_ptr() as isize);s.dirty=true;std::result::Result::Ok(())}}

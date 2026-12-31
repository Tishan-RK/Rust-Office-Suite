//! Ready-made presentations: a design with slides that only need your own words.
use super::*;
use crate::charts::{self,Series};
enum Page{/// Title and subtitle.
    Open(&'static str,&'static str),Part(&'static str,&'static str),Text(&'static str,&'static [&'static str]),Two(&'static str,&'static [&'static str],&'static [&'static str]),
    /// Title, kind, names below the axis, series.
    Chart(&'static str,&'static str,&'static [&'static str],&'static [(&'static str,&'static [f64])])}
struct Ready{name:&'static str,design:usize,pages:&'static [(Page,&'static str)]}
use Page::*;
static READY:[Ready;6]=[
    Ready{name:"Business plan",design:1,pages:&[
        (Open("Business plan","[Company name]  \u{2022}  [Date]"),"Say who you are and what you ask for in one sentence."),
        (Text("The problem",&["Who has the problem","What it costs them today","Why nothing on the market solves it"]),"One real example says more than numbers."),
        (Text("Our solution",&["What we offer, in one sentence","What is different about it","What customers say so far"]),""),
        (Two("The market",&["Customers","Who buys from us first","How many there are"],&["Competitors","Who else they could choose","Why they choose us"]),""),
        (Chart("Income and costs","column",&["Year 1","Year 2","Year 3","Year 4"],&[("Income",&[40.0,95.0,180.0,290.0]),("Costs",&[70.0,90.0,125.0,170.0])]),"The figures are examples. Click the chart and choose Edit data."),
        (Text("What we need",&["Amount and what it pays for","People we want to hire","Next steps and dates"]),"End with the one thing you want from the audience.")]},
    Ready{name:"Project report",design:6,pages:&[
        (Open("Project report","[Project]  \u{2022}  [Month]"),""),
        (Text("At a glance",&["On time: yes or no, and why","Within budget: yes or no, and why","Most important result this month"]),"Those who read only one slide read this one."),
        (Two("Done and next",&["Done","[Result 1]","[Result 2]"],&["Next","[Step 1 and date]","[Step 2 and date]"]),""),
        (Chart("Progress","line",&["Week 1","Week 2","Week 3","Week 4","Week 5"],&[("Planned",&[10.0,25.0,45.0,70.0,100.0]),("Done",&[8.0,27.0,41.0,66.0,92.0])]),"The figures are examples. Click the chart and choose Edit data."),
        (Text("Risks",&["What could go wrong","What we do about it","Decisions we need"]),"")]},
    Ready{name:"Sales review",design:4,pages:&[
        (Open("Sales review","[Quarter]  \u{2022}  [Team]"),""),
        (Chart("Sales by month","column",&["January","February","March"],&[("Last year",&[42.0,38.0,51.0]),("This year",&[47.0,45.0,58.0])]),"The figures are examples. Click the chart and choose Edit data."),
        (Chart("Where it comes from","doughnut",&["Online","Shops","Partners","Other"],&[("Sales",&[45.0,30.0,18.0,7.0])]),""),
        (Two("What we learned",&["Worked well","[Example]","[Example]"],&["To improve","[Example]","[Example]"]),""),
        (Text("Goals for the next quarter",&["[Goal and number]","[Goal and number]","Who does what"]),"")]},
    Ready{name:"Lesson",design:5,pages:&[
        (Open("Lesson title","[Subject]  \u{2022}  [Class]"),""),
        (Text("Today you will learn",&["[First goal]","[Second goal]","[Third goal]"]),"Ask what they already know."),
        (Text("Key idea",&["Explain it in one sentence","Show an example","Show what it is not"]),""),
        (Two("Try it yourself",&["Task","What to do","How long you have"],&["Help","A hint","Where to look it up"]),""),
        (Text("What we remember",&["[Point 1]","[Point 2]","Homework and date"]),"")]},
    Ready{name:"Research talk",design:2,pages:&[
        (Open("Title of the study","[Authors]  \u{2022}  [Institute]"),""),
        (Text("Question",&["What we want to know","Why it matters","What is known already"]),""),
        (Text("Method",&["Who or what was studied","What was measured","How it was analysed"]),""),
        (Chart("Results","bar",&["Group A","Group B","Group C"],&[("Before",&[12.0,14.0,13.0]),("After",&[19.0,15.0,24.0])]),"The figures are examples. Click the chart and choose Edit data."),
        (Text("Conclusion",&["The answer in one sentence","Limits of the study","What comes next"]),""),
        (Part("Questions?","[Name]  \u{2022}  [E-mail]"),"")]},
    Ready{name:"Team meeting",design:3,pages:&[
        (Open("Team meeting","[Date]  \u{2022}  [Place]"),""),
        (Text("Agenda",&["News","Current work","Decisions","Questions"]),""),
        (Two("Current work",&["Going well","[Topic and person]","[Topic and person]"],&["Needs help","[Topic and person]","[Topic and person]"]),""),
        (Text("Decisions",&["[Decision, person, date]","[Decision, person, date]"]),"Write down the decisions during the meeting."),
        (Part("Thank you","Next meeting: [date]"),"")]}];
pub(super) const COUNT:usize=READY.len();
pub(super) fn name(n:usize)->&'static str{READY[n%COUNT].name}
/// The file it is based on and its slides. `only` stops after so many.
pub(super) fn build(n:usize,only:usize)->Res<(Pack,Vec<(Slide,Vec<Object>)>)>{
    let r=&READY[n%COUNT];let pack=pptx::skeleton(&DESIGNS[r.design],WIDE.0,WIDE.1)?;let kinds=pptx::layouts(&pack);let mut out=vec![];
    for (p,notes) in r.pages.iter().take(only){
        let kind=match p{Open(..)=>"title",Part(..)=>"secHead",Two(..)=>"twoObj",_=>"obj"};let l=kinds.iter().find(|l|l.2==kind).or(kinds.first()).ok_or_else(||bad("No layouts"))?;let (mut s,mut o)=pptx::fresh(&pack,&l.0,WIDE.0,WIDE.1)?;s.notes=(*notes).into();
        let words:Vec<String>=match p{Open(a,b)|Part(a,b)=>vec![(*a).into(),(*b).into()],Text(t,v)=>vec![(*t).into(),v.join("\n")],Two(t,a,b)=>vec![(*t).into(),a.join("\n"),b.join("\n")],Chart(t,..)=>vec![(*t).into()]};
        for (o,t) in o.iter_mut().zip(words){let mark=o.tag.hint.starts_with(crate::box_text::BULLET);let head=matches!(p,Two(..)) as usize;if let Some(s)=o.shape_mut(){s.text.text=if mark{t.split('\n').enumerate().map(|(i,l)|if i<head{l.to_owned()}else{format!("{}{l}",crate::box_text::BULLET)}).collect::<Vec<_>>().join("\n")}else{t};s.text.raw.clear();}settle(o);}
        if let Chart(_,kind,cats,rows)=p&&let Some(old)=o.get_mut(1){let mut c=charts::Chart::sample(kind);c.title.clear();c.cats=cats.iter().map(|v|(*v).into()).collect();c.series=rows.iter().map(|(n,v)|Series{name:(*n).into(),vals:v.iter().map(|v|Some(*v)).collect(),color:None}).collect();
            let theme=&s.theme;for (i,q) in c.series.iter_mut().enumerate(){if !charts::round(kind){q.color=Some(theme.color(4+i));}}
            let mut n=Object::new(old.w,old.h,Kind::Chart(c));n.place=old.place.clone();if old.tag.ph!="body"{n.tag.ph=old.tag.ph.clone();n.tag.idx=old.tag.idx;}*old=n;}
        out.push((s,o));
    }std::result::Result::Ok((pack,out))
}

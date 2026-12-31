use crate::docx::{Document,Paragraph,Run,Style,Spacing,Align,ListKind,Table,Row,Cell};
pub const CATEGORIES:[&str;6]=["All","Business","Personal","Academic","Finance","Planning"];
pub struct Template {pub name:&'static str,pub category:usize,pub subtitle:&'static str,pub sections:&'static [(&'static str,&'static str)],pub headers:&'static [&'static str]}
macro_rules! t {($n:literal,$c:literal,$s:literal,[$(($h:literal,$b:literal)),*],[$($col:literal),*])=>{Template{name:$n,category:$c,subtitle:$s,sections:&[$(($h,$b)),*],headers:&[$($col),*]}}}
pub static TEMPLATES:&[Template]=&[
t!("Business letter",1,"Formal correspondence",[("","[Sender name]\n[Address]\n[Email] | [Phone]\n[Date]"),("","[Recipient name]\n[Company]\n[Address]"),("Subject","[Purpose of correspondence]"),("Dear [Recipient],","[Explain the purpose and requested response.]"),("Sincerely,","[Your name]")],[]),
t!("Meeting agenda",1,"Prepare a focused meeting",[("Meeting details","[Date] | [Time] | [Location]\nChair: [Name]"),("Objective","[What decision or outcome is required?]"),("Preparation","[Documents to read before the meeting]")],["Time","Topic","Presenter"]),
t!("Meeting minutes",1,"Record decisions and actions",[("Meeting","[Date and location]\nAttendees: [Names]"),("Discussion","[Summarise the key points]"),("Decisions","[Record decisions and rationale]"),("Next meeting","[Date and time]")],["Action","Owner","Due"]),
t!("Project proposal",1,"Present a new initiative",[("Executive summary","[Describe the opportunity and proposed outcome]"),("Scope","[Deliverables and exclusions]"),("Approach","[Method and milestones]"),("Investment","[Estimated resources and costs]"),("Approval","[Decision required]")],[]),
t!("Business report",1,"Structured analytical report",[("Executive summary","[Principal findings and recommendation]"),("Background","[Context and purpose]"),("Findings","[Evidence and interpretation]"),("Recommendations","[Actions and priorities]"),("Appendix","[Supporting material]")],[]),
t!("Internal memo",1,"Communicate a decision",[("","TO: [Recipient]\nFROM: [Author]\nDATE: [Date]\nRE: [Subject]"),("Purpose","[State why this memo is being issued]"),("Details","[Outline the decision or update]"),("Action required","[Next steps and deadlines]")],[]),
t!("Standard procedure",1,"Document repeatable work",[("Purpose and scope","[Process covered]"),("Responsibilities","[Roles and accountability]"),("Materials","[Required tools and resources]"),("Procedure","[Step-by-step instructions]"),("Quality checks","[Acceptance criteria]")],["Step","Check","Owner"]),
t!("Professional resume",2,"Skills and experience",[("","[Full name]\n[City] | [Email] | [Phone]"),("Profile","[Two or three sentences about your experience and goals]"),("Experience","[Role] — [Organisation] | [Dates]\n[Achievement and measurable result]"),("Education","[Qualification] — [Institution]"),("Skills","[Relevant skills and certifications]")],[]),
t!("Cover letter",2,"Introduce an application",[("","[Your name] | [Contact]\n[Date]\n[Hiring manager]"),("Dear [Hiring manager],","[Introduce the role and your interest]"),("Relevant experience","[Connect your experience to the position]"),("","[Thank the reader and invite a conversation]\nKind regards,\n[Your name]")],[]),
t!("Personal letter",2,"Simple personal stationery",[("","[Date]"),("Dear [Name],","[Write your message here]"),("","[Closing]\n[Your name]")],[]),
t!("Travel itinerary",2,"Plan a journey",[("Destination","[Destination and dates]"),("Reservations","[Accommodation and travel details]"),("Contacts","[Emergency and travel contacts]")],["Date","Activity","Booking / location"]),
t!("Personal goals",2,"Plan meaningful progress",[("Vision","[What matters most to you?]"),("Priorities","[Identify your three main priorities]"),("Reflection","[Review progress and lessons each week]")],["Goal","Next action","Target date"]),
t!("Recipe card",2,"Organise a favourite recipe",[("","[Recipe name] | Serves [#] | Time [# min]"),("Ingredients","[List ingredients and quantities]"),("Method","[Write preparation and cooking steps]"),("Notes","[Variations, storage and serving ideas]")],[]),
t!("Academic essay",3,"Structured academic writing",[("","[Name] | [Course] | [Date]"),("Introduction","[Context, question and thesis]"),("Discussion","[Develop an evidence-based argument]"),("Conclusion","[Summarise and address the question]"),("References","[List sources in the required citation style]")],[]),
t!("Lab report",3,"Record an experiment",[("Aim","[Research question]"),("Materials and method","[Equipment and procedure]"),("Results","[Summarise observations]"),("Discussion","[Interpret and evaluate uncertainties]"),("Conclusion","[Answer the aim]")],["Trial","Measurement","Observation"]),
t!("Research proposal",3,"Plan a research project",[("Research question","[Question and significance]"),("Literature review","[Relevant research and gap]"),("Methodology","[Design, data and analysis]"),("Ethics and limitations","[Risks and mitigation]"),("Timeline","[Milestones]")],[]),
t!("Study notes",3,"Capture and review learning",[("Topic","[Subject and date]"),("Key concepts","[Summarise important ideas]"),("Examples","[Worked examples]"),("Review questions","[Questions to practise]"),("Summary","[Explain the topic in your own words]")],[]),
t!("Lesson plan",3,"Prepare a teaching session",[("Learning objectives","[What learners should be able to do]"),("Resources","[Materials and preparation]"),("Assessment","[How learning will be checked]")],["Duration","Activity","Learning outcome"]),
t!("Book review",3,"Analyse a reading",[("","[Title] by [Author]"),("Overview","[Brief summary]"),("Analysis","[Themes, arguments and examples]"),("Evaluation","[Strengths and limitations]"),("Recommendation","[Intended audience]")],[]),
t!("Invoice",4,"Itemised billing document",[("","[Business name] | [ABN / registration if applicable]\n[Address] | [Email]"),("Bill to","[Client name and address]\nInvoice no: [Number] | Date: [Date] | Due: [Date]"),("Payment","[Payment details and terms]")],["Description","Qty","Unit price","Amount"]),
t!("Quotation",4,"Present prices and terms",[("","[Business name] | Quote [Number]\nPrepared for: [Client] | Valid until: [Date]"),("Scope of work","[Description and exclusions]"),("Terms","[Payment and acceptance conditions]")],["Item","Quantity","Price","Total"]),
t!("Expense report",4,"Track reimbursable costs",[("","Employee: [Name] | Period: [Dates]"),("Approval","[Approver and date]\nAttach receipts to the submitted report.")],["Date","Description","Category","Amount"]),
t!("Monthly budget",4,"Plan income and expenditure",[("","Month: [Month and year]\nCurrency: [Currency]"),("Summary","Expected income: [Amount]\nExpected expenditure: [Amount]\nRemaining: [Amount]")],["Category","Planned","Actual"]),
t!("Receipt",4,"Record a payment",[("","[Seller details] | Receipt [Number]\nReceived from: [Payer]\nDate: [Date] | Payment method: [Method]"),("Confirmation","Received by: [Name]\nTotal paid: [Amount]")],["Description","Amount"]),
t!("Project plan",5,"Organise delivery milestones",[("Objective","[Desired outcome]"),("Scope and constraints","[Boundaries, resources and dependencies]"),("Success criteria","[Measurable outcomes]")],["Milestone","Owner","Due","Status"]),
t!("Risk register",5,"Track project risks",[("","Project: [Name] | Review date: [Date]"),("Review method","[Define likelihood, impact and review cadence]")],["Risk","Likelihood","Impact","Mitigation","Owner"]),
t!("Weekly planner",5,"Plan your week",[("","Week commencing: [Date]"),("Top priorities","[Three most important outcomes]"),("Weekly review","[What worked? What will change?]")],["Day","Tasks","Appointments"]),
t!("Event plan",5,"Coordinate an event",[("Event brief","[Purpose, date, venue and audience]"),("Logistics","[Equipment, suppliers and accessibility]"),("Contingencies","[Backup plans and contacts]")],["Task","Owner","Deadline"]),
t!("Task checklist",5,"Track work items",[("","Project: [Name] | Date: [Date]"),("Completion criteria","[What must be true before the work is complete?]")],["Done","Task","Notes"]),
t!("Decision record",5,"Document reasoning",[("Decision","[What needs to be decided?]"),("Context","[Constraints and relevant facts]"),("Options","[Alternatives considered]"),("Rationale","[Selected option and reasons]"),("Follow-up","[Owner and review date]")],[]),
];
pub fn matching(category:usize,query:&str)->Vec<usize>{let q=query.trim().to_lowercase();TEMPLATES.iter().enumerate().filter(|(_,t)|(category==0||t.category==category)&&format!("{} {} {}",t.name,t.subtitle,CATEGORIES[t.category]).to_lowercase().contains(&q)).map(|(i,_)|i).collect()}
pub fn accent(category:usize)->u32{[0x155bc5,0x144c86,0x794c83,0x176c6a,0x23704c,0x99572c][category.min(5)]}
pub fn build(index:usize)->Option<Document>{
 let t=TEMPLATES.get(index)?;let color=accent(t.category);
 let mut d=Document::default();
 let para=|text:&str,size:u16,bold:bool,color:u32,after:i32,align:Align|Paragraph{align,runs:vec![Run{text:text.into(),style:Style{size,bold,color,font:"Calibri".into(),..Style::default()}}],spacing:Spacing{before:0,after,line:276,..Spacing::default()},..Paragraph::default()};
 let centered=matches!(t.name,"Academic essay"|"Book review"|"Lab report");
 d.paragraphs.push(para(t.name,if centered{52}else{60},true,color,240,if centered{Align::Center}else{Align::Left}));
 for (heading,body) in t.sections{
   if !heading.is_empty(){d.paragraphs.push(Paragraph{heading:1,..para(heading,28,true,color,70,Align::Left)});}
   for line in body.split('\n'){d.paragraphs.push(para(line,23,false,0x202630,100,Align::Left));}
 }
 if !t.headers.is_empty(){
   let band=d.setup.width-d.setup.left-d.setup.right;
   let count=t.headers.len();
   let mut rows=vec![];
   for i in 0..4{rows.push(Row{head:false,cells:t.headers.iter().map(|h|Cell{width:band/count as i32,look:Default::default(),paragraphs:vec![para(if i==0{h}else{""},22,i==0,if i==0{color}else{0},60,Align::Left)]}).collect()});}
   d.tables.push(Table{at:d.paragraphs.len(),rows});
   if matches!(t.name,"Invoice"|"Quotation"){d.paragraphs.push(para("Subtotal: [Amount]\nTax (if applicable): [Amount]\nTotal: [Amount]",24,true,color,100,Align::Right));}
   else {d.paragraphs.push(Paragraph::default());}
 }
 if t.name=="Task checklist"{d.paragraphs.push(Paragraph{list:ListKind::Bullet,..para("Review and confirm completion",23,false,0,100,Align::Left)});}
 Some(d)
}
#[cfg(test)]mod tests{use super::*;use crate::docx;
 #[test]fn all_templates_roundtrip(){assert_eq!(TEMPLATES.len(),30);let path=std::env::temp_dir().join(format!("office-template-{}.docx",std::process::id()));for i in 0..TEMPLATES.len(){let d=build(i).unwrap();assert!(d.setup.valid());docx::atomic_write(&path,&docx::encode_docx(&d).unwrap()).unwrap();let actual=docx::read_docx(&path).unwrap();assert_eq!(actual.plain(),d.plain(),"{}",TEMPLATES[i].name);assert_eq!(actual.tables.len(),d.tables.len());assert_eq!(actual.paragraphs.iter().map(|p|p.heading).collect::<Vec<_>>(),d.paragraphs.iter().map(|p|p.heading).collect::<Vec<_>>());if let Some(dir)=std::env::var_os("OFFICE_TEMPLATE_EXPORT"){let dir=std::path::PathBuf::from(dir);std::fs::create_dir_all(&dir).unwrap();docx::atomic_write(&dir.join(format!("{}.docx",TEMPLATES[i].name)),&docx::encode_docx(&d).unwrap()).unwrap();}}std::fs::remove_file(path).unwrap();}
 #[test]fn filter_templates(){assert_eq!(matching(0,"").len(),30);assert_eq!(matching(4,"invoice").len(),1);assert!(matching(2,"invoice").is_empty());assert!(build(30).is_none());}
}

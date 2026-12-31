use super::*;
unsafe fn window()->(HWND,*mut State){unsafe{let h=create(null_mut(),false,None,false);let p=tabs::state(h);MoveWindow(h,0,0,1300,860,0);blank(&mut *p,0).unwrap();super::super::layout(h,&mut *p);(h,p)}}
unsafe fn done(h:HWND,p:*mut State){unsafe{(*p).dirty=false;DestroyWindow(h);}}
unsafe fn no_keys(){unsafe{SetKeyboardState([0u8;256].as_ptr());}}
unsafe fn words(s:&State,i:usize)->Vec<String>{unsafe{objects_on(s,i).iter().map(|o|text_of(&o.1)).collect()}}
unsafe fn write(h:HWND,s:&mut State,n:usize,t:&str){unsafe{let v=objects_on(s,s.view.active);choose(h,s,&[v[n].0]);let mut o=(*v[n].1).clone();{let q=o.shape_mut().unwrap();q.text.text=t.into();q.text.raw.clear();}settle(&mut o);things::put(h,s,v[n].0,o).unwrap();}}
unsafe fn run(h:HWND,p:*mut State,c:Sl){unsafe{(*p).status.clear();command(h,p,Cmd::Sl(c));}}
unsafe fn seen(s:&State)->(usize,usize){(s.view.active,s.pages.len())}
/// Pixels for a place on the shown slide.
unsafe fn at(h:HWND,s:&State,x:i32,y:i32)->(i32,i32){unsafe{let r=pages::sheet_place(h,s,s.view.active).unwrap();((r.0+x as f32*r.2) as i32,(r.1+y as f32*r.2) as i32)}}
#[test]fn slides_are_added_moved_copied_and_undone(){unsafe{no_keys();
    let (h,p)=window();let s=&mut *p;assert_eq!(seen(s),(0,1));assert!(!s.dirty&&s.deck.is_some()&&!s.ruler);assert!(tabs::title(h).starts_with("Presentation"));let first=words(s,0).len();assert!(first>=2);
    write(h,s,0,"Opening");run(h,p,Sl::New);assert_eq!(seen(s),(1,2),"{}",s.status);write(h,s,0,"Second");run(h,p,Sl::New);write(h,s,0,"Third");assert_eq!(seen(s),(2,3));
    let titles=|s:&State|(0..s.pages.len()).map(|i|words(s,i)[0].clone()).collect::<Vec<_>>();assert_eq!(titles(s),["Opening","Second","Third"]);
    run(h,p,Sl::Up);assert_eq!((titles(s),seen(s)),(vec!["Opening".into(),"Third".into(),"Second".into()],(1,3)));run(h,p,Sl::Copy);assert_eq!((titles(s),seen(s)),(vec!["Opening".into(),"Third".into(),"Third".into(),"Second".into()],(2,4)));
    run(h,p,Sl::Delete);assert_eq!(titles(s),["Opening","Third","Second"]);for _ in 0..3{command(h,p,Cmd::Undo);}assert_eq!(titles(s),["Opening","Second","Third"]);for _ in 0..3{command(h,p,Cmd::Redo);}assert_eq!(titles(s),["Opening","Third","Second"]);
    // What is on a slide stays with it, and so does what belongs to the slide itself.
    show_slide(h,s,1);run(h,p,Sl::Turn(2));run(h,p,Sl::Hide);run(h,p,Sl::Down);assert_eq!(seen(s).0,2);let l=slide(s,2).unwrap();assert!(l.hidden&&l.turn==2);assert!(!slide(s,1).unwrap().hidden);
    let b=output(s).unwrap();let d=pptx::open(&b).unwrap();assert_eq!(d.slides.len(),3);assert!(d.slides[2].0.hidden&&d.slides[2].0.turn==2);assert_eq!(text_of(&d.slides[2].1[0]),"Third");if let Some(o)=std::env::var_os("OFFICE_PDUMP"){fs::write(PathBuf::from(o).join("editor.b.pptx"),&b).unwrap();}
    for _ in 0..3{run(h,p,Sl::Delete);}assert_eq!(seen(s).1,1,"the last slide stays");done(h,p);
}}
#[test]fn boxes_are_written_in_and_objects_go_where_they_belong(){unsafe{no_keys();
    let (h,p)=window();let s=&mut *p;run(h,p,Sl::New);let v=objects_on(s,1);let body=v.iter().find(|o|matches!(o.1.tag.ph.as_str(),"obj"|"body"|"")).unwrap().1.clone();
    // A click into the empty box starts writing.
    let (x,y)=at(h,s,body.place.x+body.w/2,body.place.y+300);assert!(things::press(h,p,x,y));things::release(h,s,x,y);assert!(things::text_edit(s).is_some(),"{}",s.status);let e=things::text_edit(s).unwrap();send(e,0xc2,1,wide("First point\rSecond point").as_ptr() as isize);
    let n=s.pages.len();things::end_text(h,s,true);assert_eq!(s.pages.len(),n);let w=words(s,1);assert!(w.iter().any(|t|t.contains("Second point")),"{w:?}");
    let q=objects_on(s,1).into_iter().find(|o|text_of(&o.1).contains("Second")).unwrap().1;let (a,b)=(q.shape().unwrap(),body.shape().unwrap());assert_eq!((a.text.size,a.text.color,&a.text.font),(b.text.size,b.text.color,&b.text.font),"the look of the layout stays");assert_eq!(q.tag.ph,body.tag.ph);
    // A new shape wears the colours of the design and lies on this slide.
    let mut o=Object::new(3000,2000,Kind::Shape(Shape::named("ellipse")));suit(s,o.shape_mut().unwrap());insert(h,s,o).unwrap();let v=objects_on(s,1);let k=s.things.pick.clone().unwrap();assert!(v.iter().any(|o|o.0==k.cp));assert_eq!(k.object.shape().unwrap().fill.color,slide(s,1).unwrap().theme.color(4));assert_eq!(s.pages.len(),2);assert!(objects_on(s,0).len()<v.len());
    // Two objects are dragged together, and one step back puts both back.
    let all:Vec<i32>=v.iter().map(|o|o.0).collect();let two=[all[all.len()-1],all[0]];choose(h,s,&two);let was:Vec<_>=objects_on(s,1).iter().map(|o|(o.0,o.1.place.x,o.1.place.y)).collect();let c=objects_on(s,1).last().unwrap().1.clone();let a=at(h,s,c.place.x+c.w/2,c.place.y+c.h/2);
    assert!(things::press(h,p,a.0,a.1));things::drag(h,s,a.0+40,a.1+10);things::drag(h,s,a.0+90,a.1-37);things::release(h,s,a.0+90,a.1-37);let now:Vec<_>=objects_on(s,1).iter().map(|o|(o.0,o.1.place.x,o.1.place.y)).collect();let by:Vec<_>=was.iter().zip(&now).map(|(a,b)|(b.1-a.1,b.2-a.2)).collect();let last=by.len()-1;assert!(by[0]!=(0,0)&&by[0]==by[last],"{by:?} {}",s.status);assert!(by[1..last].iter().all(|v|*v==(0,0)),"{by:?}");
    command(h,p,Cmd::Undo);let back:Vec<_>=objects_on(s,1).iter().map(|o|(o.0,o.1.place.x,o.1.place.y)).collect();assert_eq!(back,was);
    // Copies between slides keep their place.
    choose(h,s,&[*all.last().unwrap()]);command(h,p,Cmd::Copy);show_slide(h,s,0);let n=objects_on(s,0).len();command(h,p,Cmd::PasteText);let v=objects_on(s,0);assert_eq!(v.len(),n+1,"{}",s.status);assert_eq!((v[n].1.place.x,v[n].1.place.y),(c.place.x,c.place.y));
    choose(h,s,&[v[n].0]);command(h,p,Cmd::Obj(things::Ob::Delete));assert_eq!((objects_on(s,0).len(),s.pages.len()),(n,2));done(h,p);
}}
#[test]fn designs_layouts_footers_tables_and_effects(){unsafe{no_keys();
    let (h,p)=window();let s=&mut *p;write(h,s,0,"Title words");run(h,p,Sl::New);write(h,s,0,"More words");
    run(h,p,Sl::Design(3));assert_eq!(seen(s),(1,2),"{}",s.status);let l=slide(s,0).unwrap();assert_eq!(l.theme.head,DESIGNS[3].theme().head);assert_eq!((words(s,0)[0].as_str(),words(s,1)[0].as_str()),("Title words","More words"));assert!(active(s,Sl::Design(3))&&!active(s,Sl::Design(0)));
    let t=table(&[vec!["Name".into(),"Sum".into()],vec!["Pens".into(),"12".into()]],&slide(s,1).unwrap().theme,12000);insert(h,s,t).unwrap();let k=s.things.pick.clone().unwrap();assert!(is_table(&k.object));
    let n=objects_on(s,1);choose(h,s,&[n[0].0]);run(h,p,Sl::Effect(2));choose(h,s,&[n.last().unwrap().0]);run(h,p,Sl::Effect(3));assert_eq!(effects(&objects_on(s,1)).len(),2);assert!(all_effects(s,1));run(h,p,Sl::With);assert_eq!(effects(&objects_on(s,1)).len(),1);run(h,p,Sl::With);run(h,p,Sl::Earlier);assert_eq!(effects(&objects_on(s,1))[0][0].1.label(),"Table");
    run(h,p,Sl::Notes);let e=s.deck.as_ref().unwrap().notes;SetWindowTextW(e,wide("Remember this").as_ptr());noted(s);show_slide(h,s,0);assert_eq!((slide(s,1).unwrap().notes.as_str(),slide(s,0).unwrap().notes.as_str()),("Remember this",""));
    resize(h,s,(14400,10800)).unwrap();assert_eq!((s.setup.width,s.pages.len()),(14400,2));assert!(objects_on(s,0).iter().all(|o|o.1.place.x>=0&&o.1.place.x+o.1.w<=14400));
    let b=output(s).unwrap();let d=pptx::open(&b).unwrap();assert_eq!((d.width,d.slides.len()),(14400,2));assert_eq!(d.slides[1].0.notes,"Remember this");assert!(d.slides[1].1.iter().any(is_table));if let Some(o)=std::env::var_os("OFFICE_PDUMP"){fs::write(PathBuf::from(o).join("design.b.pptx"),&b).unwrap();}
    // A PDF of the slides, one page each.
    let f=std::env::temp_dir().join(format!("office-slides-{}.pdf",std::process::id()));export_pdf(s.edit,s.setup,&s.parts,&f).unwrap();let t=fs::read(&f).unwrap();assert!(t.starts_with(b"%PDF"));fs::remove_file(f).unwrap();assert!(file_menu::copy_bytes(s,4).unwrap().starts_with(b"\x89PNG"));assert!(plain(s).contains("Title words"));
    // A document takes the window back.
    super::super::blank(s);assert!(s.deck.is_none()&&s.ruler&&s.zoom==100&&s.setup.left>0);assert!(raw_units(s.edit).unwrap().iter().all(|u|*u!=65532));done(h,p);
}}
#[test]fn the_show_runs_and_goes_back(){unsafe{no_keys();
    let (h,p)=window();let s=&mut *p;run(h,p,Sl::New);run(h,p,Sl::New);run(h,p,Sl::New);show_slide(h,s,1);let v=objects_on(s,1);write(h,s,0,"One");choose(h,s,&[v[0].0]);run(h,p,Sl::Effect(1));show_slide(h,s,2);run(h,p,Sl::Hide);
    {   // The view of the speaker moves the show and closes with it.
        let v=show::present(h,s,0);let w=show::behind(v);assert!(w!=v);let click=|i:usize|{let (x,y)=show::button(v,i);SendMessageW(v,WM_LBUTTONDOWN,0,(y<<16|x) as LPARAM);SendMessageW(v,WM_PAINT,0,0);};click(1);assert_eq!(show::at(w).0,1);click(0);assert_eq!(show::at(w).0,0);SendMessageW(v,WM_KEYDOWN,VK_RIGHT as usize,0);assert_eq!(show::at(w).0,1);click(5);click(4);click(3);click(2);assert!(IsWindow(v)!=0);click(6);assert!(IsWindow(v)==0&&IsWindow(w)==0);
    }
    let w=show::start(h,s,0);assert!(!w.is_null());let press=|k:u16|{SendMessageW(w,WM_KEYDOWN,k as usize,0);};assert_eq!(show::at(w),(0,0,false));press(VK_RIGHT);assert_eq!(show::at(w),(1,0,false));press(VK_SPACE);assert_eq!(show::at(w),(1,1,false));press(VK_RIGHT);assert_eq!(show::at(w),(3,0,false),"hidden slides are left out");press(VK_LEFT);assert_eq!(show::at(w),(1,1,false));press(VK_LEFT);press(VK_LEFT);assert_eq!(show::at(w).0,0);
    press(b'4' as u16);press(VK_RETURN);assert_eq!(show::at(w).0,3);press(VK_RIGHT);assert!(show::at(w).2);press(VK_ESCAPE);assert_eq!(IsWindow(w),0);assert_eq!(s.view.active,3);done(h,p);
}}
/// Real files go through the window without a change, and can be looked at.
#[test]fn real_files_through_the_window(){unsafe{no_keys();
    let Some(dir)=std::env::var_os("OFFICE_PPTX") else{return};let num=|n:&str,d:usize|std::env::var(n).ok().and_then(|v|v.parse().ok()).unwrap_or(d);let (shard,shards)=(num("OFFICE_SHARD",0),num("OFFICE_SHARDS",1));let shots=std::env::var_os("OFFICE_SHOTS");
    let mut files:Vec<_>=fs::read_dir(dir).unwrap().flatten().map(|e|e.path()).collect();files.sort();let (mut good,mut bad)=(0,0);let (h,p)=window();
    for f in files.iter().skip(shard).step_by(shards){let name=f.file_stem().unwrap().to_string_lossy().into_owned();let s=&mut *p;let bytes=fs::read(f).unwrap();if let Err(e)=open(s,f){println!("BAD {name}: {e}");bad+=1;continue;}
        super::super::layout(h,s);let n=s.pages.len();let was=Pack::open(&bytes).unwrap();let d=pptx::open(&bytes).unwrap();let out=match output(s){std::result::Result::Ok(b)=>Pack::open(&b).unwrap(),Err(e)=>{println!("BAD {name}: {e}");bad+=1;continue;}};
        let lost:Vec<_>=was.parts.iter().filter(|(k,v)|!k.ends_with(".rels")&&out.parts.get(*k).is_none_or(|w|w!=*v)).map(|v|v.0.clone()).collect();
        if n!=d.slides.len().max(1){println!("BAD {name}: {n} pages for {} slides",d.slides.len());bad+=1;}else if !lost.is_empty()&&!d.slides.is_empty(){println!("BAD {name}: changed {lost:?}");bad+=1;}else{good+=1;}
        if let Some(o)=&shots{for i in 0..n.min(4){s.view.active=i;let b=file_menu::copy_bytes(s,4).unwrap();fs::write(PathBuf::from(o).join(format!("{name}-{}.png",i+1)),b).unwrap();}}s.dirty=false;}
    println!("SUMMARY window good {good} failed {bad}");assert_eq!(bad,0);done(h,p);
}}
#[test]fn ready_made_presentations_open_and_are_saved(){unsafe{no_keys();
    for n in DESIGNS.len()..DECKS{let (h,p)=window();let s=&mut *p;blank(s,n).unwrap();super::super::layout(h,s);assert!(s.dirty&&s.pages.len()>=5&&tabs::title(h).starts_with(deck_name(n)));
        for i in 0..s.pages.len(){let v=objects_on(s,i);assert!(v.iter().all(|o|!matches!(&o.1.kind,Kind::Shape(q) if !o.1.tag.ph.is_empty()&&q.text.text.is_empty())),"an empty box on slide {i} of {}",deck_name(n));for o in &v{if o.1.shape().is_some(){assert!(crate::box_text::needed(&o.1)<=o.1.h+30,"text does not fit on slide {i} of {}",deck_name(n));}}}
        let b=output(s).unwrap();let d=pptx::open(&b).unwrap();assert_eq!(d.slides.len(),s.pages.len());assert_eq!(text_of(&d.slides[1].1[0]),words(s,1)[0]);if let Some(o)=std::env::var_os("OFFICE_EVERYTHING"){fs::write(PathBuf::from(o).join(format!("ready-{n}.b.pptx")),&b).unwrap();}done(h,p);}
}}
unsafe fn wait(ms:u64,mut f:impl FnMut()->bool)->bool{unsafe{let from=std::time::Instant::now();while from.elapsed().as_millis()<ms as u128{let mut m:MSG=std::mem::zeroed();while PeekMessageW(&mut m,null_mut(),0,0,PM_REMOVE)!=0{TranslateMessage(&m);DispatchMessageW(&m);}if f(){return true;}std::thread::sleep(std::time::Duration::from_millis(15));}false}}
#[test]fn sound_and_video_are_kept_changed_and_played(){unsafe{no_keys();
    use crate::media;let (h,p)=window();let s=&mut *p;let dir=std::env::temp_dir().join(format!("office-media-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();let wav=dir.join("Tone.wav");fs::write(&wav,media::tests::tone(1500)).unwrap();
    run(h,p,Sl::New);run(h,p,Sl::New);show_slide(h,s,1);clips::insert_clip(h,s,&wav).unwrap();let k=s.things.pick.clone().unwrap();let m=k.object.tag.media.clone().unwrap();assert!(!m.video&&m.how==0&&(1400..1600).contains(&m.long),"{m:?}");assert_eq!(k.object.label(),"Sound");
    let choose_menu=|n:usize|dropdown::CHOICES.with(|c|{let mut c=c.borrow_mut();c.get_or_insert_with(Default::default).extend([n])});
    choose_menu(1);run(h,p,Sl::Clip(2));for n in [3,7]{run(h,p,Sl::Clip(n));}let set=|s:&State|s.things.pick.as_ref().unwrap().object.tag.media.clone().unwrap();let m=set(s);assert!(m.how==1&&m.again&&m.across,"{m:?} {}",s.status);
    run(h,p,Sl::Clip(1));let bar=clips::playing(h);assert!(!bar.is_null(),"{}",s.status);assert!(wait(6000,||clips::at(bar).is_some_and(|a|a.0>150)),"it plays in the window: {:?}",clips::at(bar));run(h,p,Sl::Clip(1));assert!(!clips::at(bar).unwrap().2);show_slide(h,s,0);assert!(wait(2000,||IsWindow(bar)==0),"the bar goes with the slide");
    // The file, and the same again after opening it.
    let b=output(s).unwrap();if let Some(o)=std::env::var_os("OFFICE_PDUMP").or(std::env::var_os("OFFICE_DUMP")){fs::write(PathBuf::from(o).join("sound.b.pptx"),&b).unwrap();}let d=pptx::open(&b).unwrap();let q=d.slides[1].1.iter().find(|o|o.tag.media.is_some()).unwrap();let m=q.tag.media.clone().unwrap();assert!(m.how==1&&m.again&&m.across&&!m.video&&!q.tag.kept,"{m:?}");assert_eq!(&*media::file(m.file).unwrap().0,&media::tests::tone(1500));
    let t=d.pack.text("ppt/slides/slide2.xml").unwrap();assert!(t.contains("mediacall")&&t.contains("audioFile"));let again=pptx::save(&d.pack,d.width,d.height,&d.slides.iter().map(|(s,o)|(Arc::new(s.clone()),o.iter().cloned().map(Arc::new).collect())).collect::<Vec<_>>()).unwrap();assert_eq!(pptx::open(&again).unwrap().pack.text("ppt/slides/slide2.xml").unwrap(),t,"untouched slides stay as they are");
    // In the show it starts with its slide and goes on over the next one, but not over the end.
    let w=show::start(h,s,0);assert!(show::bars(w).is_empty());SendMessageW(w,WM_KEYDOWN,VK_RIGHT as usize,0);let v=show::bars(w);assert_eq!(v.len(),1,"{}",s.status);assert!(wait(6000,||clips::at(v[0]).is_some_and(|a|a.0>150)));SendMessageW(w,WM_KEYDOWN,0x42,0);assert!(!clips::at(v[0]).unwrap().2,"a black screen is silent");SendMessageW(w,WM_KEYDOWN,0x42,0);assert!(clips::at(v[0]).unwrap().2);SendMessageW(w,WM_KEYDOWN,VK_RIGHT as usize,0);assert_eq!(show::at(w).0,2);assert_eq!(show::bars(w).len(),1);SendMessageW(w,WM_KEYDOWN,VK_RIGHT as usize,0);assert!(show::bars(w).is_empty()&&show::at(w).2);SendMessageW(w,WM_KEYDOWN,VK_ESCAPE as usize,0);
    // Deleting it takes the file out.
    show_slide(h,s,1);let v=objects_on(s,1);let c=v.iter().find(|o|o.1.tag.media.is_some()).unwrap().0;choose(h,s,&[c]);things::act(h,p,things::Ob::Delete);let d=pptx::open(&output(s).unwrap()).unwrap();assert!(!d.pack.parts.keys().any(|k|k.contains("media/media")));
    // A real video, when there is one to test with.
    if let Some(f)=std::env::var_os("OFFICE_VIDEO"){show_slide(h,s,0);clips::insert_clip(h,s,Path::new(&f)).unwrap();let k=s.things.pick.clone().unwrap();let m=k.object.tag.media.clone().unwrap();assert!(m.video&&m.long>500);let Kind::Picture(q)=&k.object.kind else{panic!()};let size=docx::pictures::dimensions(&objects::source(q.source).unwrap()).unwrap();println!("VIDEO {m:?} {size:?} {}x{}",k.object.w,k.object.h);assert!(size.0>40);
        choose_menu(2);run(h,p,Sl::Clip(2));let b=output(s).unwrap();if let Some(o)=std::env::var_os("OFFICE_PDUMP").or(std::env::var_os("OFFICE_DUMP")){fs::write(PathBuf::from(o).join("video.b.pptx"),&b).unwrap();}let d=pptx::open(&b).unwrap();assert_eq!(d.slides[0].1.iter().find_map(|o|o.tag.media.as_ref()).unwrap().how,2);
        let w=show::start(h,s,0);assert!(show::bars(w).is_empty());SendMessageW(w,WM_KEYDOWN,VK_RIGHT as usize,0);assert_eq!(show::at(w).0,0,"the click starts the video");let v=show::bars(w);println!("BARS {} {}",v.len(),s.status);assert!(wait(8000,||clips::at(v[0]).is_some_and(|a|a.0>200)),"{:?}",clips::at(v[0]));SendMessageW(w,WM_KEYDOWN,VK_ESCAPE as usize,0);}
    let _=fs::remove_dir_all(dir);done(h,p);
}}

//! Rung 112 P8: every place a vane's feed switches on the near-rule designs. Usage: r112_p8 STEP_K
use turbojet::charged_cooling::*; use turbojet::charged_fly::*; use turbojet::sandbox::*; use turbojet::atmosphere;
#[derive(Clone,PartialEq,Debug)] enum St{Run(Vec<bool>,Vec<bool>),Zone,Stop(String)}
fn main(){ std::panic::set_hook(Box::new(|_|{})); let step:f64=std::env::args().nth(1).unwrap().parse().unwrap();
 let mut jobs=vec![]; for (pi,t4d) in [(10.25,1500.0),(12.25,1500.0),(19.5,1500.0),(10.0,1240.0)]{for km in [11.0,15.0,20.0]{for m0 in [0.0,0.3,0.6]{jobs.push((pi,t4d,km,m0));}}}
 let next=std::sync::atomic::AtomicUsize::new(0); let t=std::time::Instant::now();
 std::thread::scope(|sc|{for _ in 0..4{sc.spawn(||loop{let i=next.fetch_add(1,std::sync::atomic::Ordering::Relaxed); if i>=jobs.len(){break}
  let (pi,t4d,km,m0)=jobs[i]; let g=GasModel::ThermallyPerfect; let s=Settings{gas:g,pi_c:pi,tt4:t4d,pi_f:1.0,nozzle:NozzleMode::Convergent,..Settings::defaults()};
  let cmap=MapShape::Flow.map().with_phi_surge(0.65); let (t0,p0)=atm(km);
  let fl=turbojet::engine::FlightCondition::new(t0,p0,m0);
  let e=ChargedEngine::try_new(&GasModel::Equilibrium.gas(),&g.gas(),pi,t4d,s.losses(),&Charge::default(),Air::ReSet,&s.flight(),s.mdot,MapShape::Flow.map()).unwrap();
  let at=|t4:f64|->(St,f64){match std::panic::catch_unwind(std::panic::AssertUnwindSafe(||e.try_steady(&fl,t4,&cmap))){Ok(Ok(x))=>(St::Run(x.valves().into_iter().enumerate().filter(|(r,_)|r%2==0&&*r>0).map(|(_,v)|v).collect(),x.rows.iter().enumerate().filter(|(r,_)|r%2==0&&*r>0).map(|(_,w)|w.share>0.0).collect()),x.inst.thrust),Ok(Err(e)) if e.0.starts_with(AT_SWITCH)=>(St::Zone,f64::NAN),Ok(Err(e))=>(St::Stop(e.0.chars().filter(|c|!c.is_ascii_digit()).take(60).collect()),f64::NAN),Err(_)=>(St::Stop("panic".into()),f64::NAN)}};
  let edge=|mut a:f64,mut b:f64,sa:&St|{while b-a>0.01{let m=0.5*(a+b); if same(&at(m).0,sa){a=m}else{b=m}}(a,b)};
  let mut out=String::new(); let mut t4=700.0; let mut prev=at(t4); let (mut ran,mut stop)=(0,String::new());
  while t4<2400.0{ let nt=t4+step; let now=at(nt); if let St::Run(..)=now.0{ran+=1}
   if let St::Stop(w)=&now.0{ if !stop.contains(w.as_str()){stop+=&format!(" [{nt:.0}: {w}]")}}
   if !same(&now.0,&prev.0) { if let St::Run(..)=prev.0 { if !matches!(now.0,St::Stop(_)) {
     let (a,b)=edge(t4,nt,&prev.0); let (sb,fb)=at(b); let fa=at(a).1;
     if sb==St::Zone { let mut hi=b; while at(hi).0==St::Zone{hi+=0.25; if hi>2400.0{break}} let (_,c)=edge(hi-0.25,hi,&St::Zone); let (sc_,fc)=at(c);
       out+=&format!("  zone {a:.2}..{c:.2} width {:.2} K, {:?} -> {sc_:?}, thrust step {:+.4} %\n",c-a,prev.0,100.0*(fc/fa-1.0)); }
     else { out+=&format!("  switch at {a:.2}, no zone, {:?} -> {sb:?}, thrust step {:+.4} %\n",prev.0,100.0*(fb/fa-1.0)); } }}}
   t4=nt; prev=now; }
  println!("pi {pi} design {t4d} K, {km} km Mach {m0}: {ran} points{stop}\n{out}");
 });}}); eprintln!("{:?}",t.elapsed()); }
/// Same valve positions (which vanes take air is printed, not compared).
fn same(a:&St,b:&St)->bool{match (a,b){(St::Run(x,_),St::Run(y,_))=>x==y,_=>a==b}}
fn atm(km:f64)->(f64,f64){ atmosphere::standard(1000.0*km) }

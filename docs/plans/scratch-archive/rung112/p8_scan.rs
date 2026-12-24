use turbojet::charged_cooling::*; use turbojet::flown_cooling::*; use turbojet::sandbox::*; use turbojet::hp_vane::HpVane;
use turbojet::engine::FlightCondition; use turbojet::atmosphere::standard;
type R=Result<(Vec<bool>,f64,f64,f64,Vec<f64>),String>;
#[test] fn p8(){
  let designs=[(10.25,1500.),(12.25,1500.),(19.5,1500.),(10.0,1240.)];
  let mut jobs=vec![]; for d in designs {for h in [11e3,15e3,20e3]{for m in [0.,0.3,0.6]{jobs.push((d,h,m))}}}
  let jobs=std::sync::Mutex::new(jobs);
  std::thread::scope(|sc|{for _ in 0..std::thread::available_parallelism().unwrap().get(){sc.spawn(||loop{
    let Some(((pi,td),h,m))=jobs.lock().unwrap().pop() else {break};
    let g=GasModel::ThermallyPerfect; let d=Settings{pi_c:pi,tt4:td,pi_f:1.0,gas:g,nozzle:NozzleMode::Convergent,..Settings::defaults()};
    let hw=Hardware{pi_c:pi,tt4:td,losses:d.losses(),flight:d.flight(),mdot:d.mdot};
    let e=FlownCooling::try_new(&GasModel::Equilibrium.gas(),&g.gas(),hw,MapShape::Flow.map(),HpVane::Pin,Charge::default(),Shares::ReSet).unwrap();
    let (t0,p0)=standard(h); let fl=FlightCondition::new(t0,p0,m);
    let at=|t:f64|->R{e.try_equilibrium(&fl,t,None).map(|c|(c.open.clone(),c.inst.thrust,c.inst.pi_c,c.total_share(),c.rows.iter().map(|r|r.share).collect())).map_err(|x|x.0)};
    let mut out=String::new(); let (mut prev,mut tp):(Option<R>,f64)=(None,0.); let mut n=(0,0,0);
    let mut t=600.; let mut last_ok:Option<(f64,Vec<bool>)>=None;
    while t<=2400. {
      let r=at(t); match &r {Ok(_)=>n.0+=1,Err(x) if x.contains("switch point")=>n.1+=1,Err(_)=>n.2+=1}
      if let Ok(x)=&r { if let Some((ta,oa))=&last_ok { if *oa!=x.0 && t-ta<200. {
        let edge=|mut lo:f64,mut hi:f64,want:&Vec<bool>|{ // lo has state `want`, hi not
          while (hi-lo).abs()>1e-4 {let mid=0.5*(lo+hi); if at(mid).is_ok_and(|q|q.0==*want){lo=mid}else{hi=mid}} lo};
        let (a,b)=(edge(*ta,t,oa),edge(t,*ta,&x.0));
        let (fa,fb,fs)=(at(a).unwrap(),at(b).unwrap(),at(a-1.).unwrap());
        let slope=fa.1-fs.1;
        out+=&format!("   switch {:?}->{:?} at {a:.4}..{b:.4} K: no-balance zone {:.4} K, thrust {:+.4}% raw, {:+.4}% net of slope, pi_c {:.3}->{:.3}, air {:.4}->{:.4}, that vane {:.5}->{:.5}\n",oa.iter().enumerate().filter(|x|*x.1).map(|x|x.0/2+1).collect::<Vec<_>>(),x.0.iter().enumerate().filter(|x|*x.1).map(|x|x.0/2+1).collect::<Vec<_>>(),b-a,100.*(fb.1/fa.1-1.),100.*(fb.1-fa.1-slope*(b-a))/fa.1,fa.2,fb.2,fa.3,fb.3,{let k=(0..6).find(|k|oa[*k]!=x.0[*k]).unwrap();fa.4[k]},{let k=(0..6).find(|k|oa[*k]!=x.0[*k]).unwrap();fb.4[k]});
      }} last_ok=Some((t,x.0.clone()));}
      if let Err(x)=&r { if !matches!(&prev,Some(Err(y)) if y[..20.min(y.len())]==x[..20.min(x.len())]) && !x.contains("switch point") {out+=&format!("   refused from {t}: {x}\n")}}
      prev=Some(r);tp=t; t+=5.;
    } let _=tp;
    println!("pi {pi} Tt4d {td} h {h} M {m}: ran {} zone hits {} refused {}\n{out}",n.0,n.1,n.2);
  });}});
}

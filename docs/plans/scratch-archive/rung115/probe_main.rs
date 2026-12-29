mod mixer; use mixer::*; use turbojet::{gas::*,components::*,engine::*,turbofan::*,afterburner::*};
struct R{fs:f64,tsfc:f64,v9:f64,x:Mx,s5:FlowState,s13:FlowState,f4:FlowState}
fn run(tf:&Turbofan,c:&CoreTo4,fl:&FlightCondition,a:f64,pf:f64,mc:f64,pbd:f64,pmf:f64)->Result<R,String>{
 let g=&tf.engine.gas; let st=|l:&str|c.stations.iter().find(|s|s.0==l).unwrap().1; let(s2,s3,s4)=(st("2"),st("3"),st("4")); let f=s4.far;
 let fan=Fan{alpha:a,pi_f:pf,..Fan::default()};
 let s13=Compressor::new(pf,fan.eta_f,None).apply(&FlowState{mdot:a*s2.mdot,..s2},g);
 let dh=((g.h_c(s3.tt)-g.h_c(s2.tt))+a*(g.h_c(s13.tt)-g.h_c(s2.tt)))/(0.99*(1.0+f));
 if g.h_t(s4.tt,f)-dh/0.90<=g.h_t(fl.t0,f){return Err("turbine wall".into())}
 let s5=Turbine::new(0.90,None).apply(&s4,g,dh); let s16=FlowState{pt:pbd*s13.pt,..s13};
 let x=mix(g,&s4,&s5,&s16,mc,pmf)?;
 let nz=match tf.engine.components.last(){Some((_,Component::Nozzle(n)))=>*n,_=>panic!()};
 let e=nz.try_apply(&x.s6a,&x.gas).map_err(|e|e.0)?;
 let p=try_score_total_or_static(&x.gas,&c.stations,x.s6a.far,c.v0,e.t9,e.v9,e.p9,fl.p0,g.hpr()).map_err(|e|e.0)?;
 Ok(R{fs:p.specific_thrust*(1.0+a),tsfc:p.tsfc,v9:e.v9,x,s5,s13,f4:s4})}
fn main(){
 let l=|conv|Losses{pi_d:0.97,eta_c:0.88,eta_b:0.99,pi_b:0.96,eta_t:0.90,eta_m:0.99,pi_n:0.98,nozzle_convergent:conv,..Losses::default()};
 let gases:[(&str,fn()->Gas);4]=[("cpg",Gas::default),("tpg",Gas::thermally_perfect),("reac",Gas::reacting),("eq",Gas::reacting_equilibrium)];
 let fls=[("cruise",FlightCondition::new(250.0,50000.0,0.85)),("sls",FlightCondition::new(288.15,101325.0,0.0))];
 for (gn,g) in gases{for (fnm,fl) in &fls{for conv in [false,true]{ if conv && gn!="tpg"{continue}
  for a in [0.5,1.0,2.0,4.0,6.0,8.0]{
   let tf=build_turbofan(g(),10.0,1500.0,fl.p0,l(conv),Fan{alpha:a,..Fan::default()}); let c=tf.core_to_4(fl,1.0);
   let sep=best_pi_f(&tf,&c,Fan{alpha:a,..Fan::default()});
   let mut best:Option<(f64,R)>=None; let mut mt:Option<(f64,R)>=None; let(mut lo,mut hi)=(9.0,0.0); let mut errs=std::collections::BTreeMap::new();
   let mut pf=1.02; while pf<=6.0{ match run(&tf,&c,fl,a,pf,0.4,0.99,0.99){Ok(r)=>{ if pf<lo{lo=pf} hi=pf; 
      let q=0.99*r.s13.pt/r.s5.pt; if mt.is_none()&&q>=1.0{mt=Some((pf,run(&tf,&c,fl,a,pf,0.4,0.99,0.99).unwrap()))}
      if best.as_ref().map_or(true,|b|r.tsfc<b.1.tsfc){best=Some((pf,r))}},Err(e)=>{*errs.entry(e.chars().take(60).collect::<String>()).or_insert(0)+=1;}} pf+=0.01;}
   print!("{gn} {fnm} conv{conv} a{a}: window {lo:.2}-{hi:.2} ");
   if let (Some(s),Some(b))=(sep,best){let sr=tf.try_finish(&c,Fan{alpha:a,pi_f:s.pi_f,..Fan::default()}).unwrap(); let q=0.99*b.1.s13.pt/b.1.s5.pt;
    print!("SEP pf {:.2}{} tsfc {:.3} F {:.0} V19/V9 {:.2} | MIX pf {:.2} tsfc {:.3} F {:.0} q {:.3} M16 {:.2} M6A {:.2} A16/A6 {:.2} pi {:.4} Tt {:.0} gain {:.2}%",s.pi_f,if s.at_top{"+"}else{""},s.tsfc*1e6,sr.thrust_per_core(),sr.fan.unwrap().exit.v9/sr.core.v9,b.0,b.1.tsfc*1e6,b.1.fs,q,b.1.x.m16,b.1.x.m6a,b.1.x.ar,b.1.x.pi,b.1.x.s6a.tt,100.0*(1.0-b.1.tsfc/s.tsfc));
    if let Some((pf,m))=mt{print!(" | MATCH pf {pf:.2} tsfc {:.3}",m.tsfc*1e6)
     ;if let Ok(q)=tf.try_finish(&c,Fan{alpha:a,pi_f:pf,..Fan::default()}){print!(" sep there {:.3}",q.core.performance.tsfc*1e6)}}}
   println!(" {:?}",errs);
 }}}}
 // afterburner
 for (gn,g) in [gases[1],gases[3]]{for a in [0.0,0.5,1.0,2.0]{let fl=&fls[0].1; let tf=build_turbofan(g(),20.0,1700.0,fl.p0,l(false),Fan::default());let c=tf.core_to_4(fl,1.0);
  let (gx,fr,s,dry,fd)= if a==0.0{let r=tf.engine.run(fl,1.0);(tf.engine.gas.clone(),*r.station("4"),*r.station("5"),r.performance.specific_thrust,r.performance.tsfc)}else{
   let mut p=1.05;let mut b:Option<R>=None;while p<8.0{if let Ok(r)=run(&tf,&c,fl,a,p,0.4,0.99,0.99){if 0.99*r.s13.pt>=r.s5.pt{b=Some(r);break}}p+=0.01}let b=b.unwrap();(b.x.gas,b.x.frozen,b.x.s6a,b.fs,b.tsfc)};
  for t in [1900.0,2150.0,2500.0]{let ab=Afterburner{tt7:t,..Afterburner::default()};
  match try_afterburn(&gx,&fr,&s,1.0+a,&ab,AbMode::Lit){Ok((s7,_))=>{let nz=Nozzle::new(fl.p0,0.98,None);let e=nz.try_apply(&s7,&gx).unwrap();let p=try_score_total_or_static(&gx,&c.stations,s7.far,c.v0,e.t9,e.v9,e.p9,fl.p0,gx.hpr()).unwrap();println!("AB {gn} a{a} Tt6 {:.0} {t}: F x{:.3} tsfc x{:.3} (dry {:.1} F/total {:.0})",s.tt,p.specific_thrust*(1.0+a)/dry,p.tsfc/fd,fd*1e6,p.specific_thrust)},Err(e)=>println!("AB {gn} a{a} {t} {}",e.0)}}}}
 // TF30 stream
 for (n,g) in [gases[1],gases[2]]{ for conv in [true,false]{ let mut o=vec![]; for (tt2,tr) in [(247.0,2.0),(289.0,2.0),(247.0,2.5),(289.0,2.5)]{
  let gg=g(); let f=0.018; let t0=tt2/1.128; let v0=0.8*(1.4*287.0*t0 as f64).sqrt(); let p0=23840.0; let t16=tt2*(1.0+(2.1f64.powf(0.2857)-1.0)/0.85); let pt=2.3*p0;
  let core=FlowState{tt:t16*tr,pt,mdot:1.0+f,far:f}; let by=FlowState{tt:t16,pt,mdot:1.0,far:0.0}; let nz=if conv{Nozzle::convergent(p0,1.0)}else{Nozzle::new(p0,1.0,None)};
  let e1=nz.try_apply(&core,&gg).unwrap(); let e2=try_cold_nozzle(&nz,&by,&gg).unwrap(); let th=|m:f64,r:f64,e:&NozzleExit|m*(e.v9+r*e.t9*(1.0-p0/e.p9)/e.v9);
  let un=th(1.0+f,gg.r_t_at(f),&e1)+th(1.0,gg.r_c(),&e2)-2.0*v0; let mut gains=vec![]; for pf in [1.0,0.99]{let x=mix(&gg,&core,&core,&by,0.4,pf).unwrap(); let e=nz.try_apply(&x.s6a,&x.gas).unwrap(); let mx=th(2.0+f,x.gas.r_t_at(x.s6a.far),&e)-2.0*v0; gains.push(100.0*(1.0-un/mx));} o.push((tt2,tr,gains));}
  println!("TF30 {n} conv{conv} {o:?}")}}
}

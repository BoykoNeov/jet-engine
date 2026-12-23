use crate::{charged_cooling::*,charged_fly::*,sandbox::*,sandbox_transient::*};
pub fn names()->Vec<&'static str>{vec!["capture","point off","point on","line off","line on","slam T off","slam T on","slam T fixed","slam F off","slam F on","slam F fixed"]}
pub fn run(q:&str)->f64{ let fs=FlySettings::one_shaft(); let fl=fs.flight(); let cmap=MapShape::Flow.map().with_phi_surge(0.65); let s=Settings{gas:fs.gas,nozzle:NozzleMode::Convergent,..fs.design};
 let e=|air|ChargedEngine::try_new(&fs.design.gas.gas(),&s.gas.gas(),s.pi_c,s.tt4,s.losses(),&Charge::default(),air,&fl,s.mdot,MapShape::Flow.map()).unwrap();
 let air=if q.ends_with("fixed"){Air::Fixed}else{Air::ReSet};
 let slam_on=|fuel:bool|{let e=e(air); let (a,b)=(e.try_steady(&fl,1100.0,&cmap).unwrap(),e.try_steady(&fl,1500.0,&cmap).unwrap()); let r=|lo:f64,hi:f64|move|s:f64|if s<=0.0{lo}else if s>=0.5{hi}else{lo+(hi-lo)*(s/0.5)}; let (t,w)=(r(1100.0,1500.0),r(a.fuel_flow(),b.fuel_flow())); e.slam(&fl,|s|if fuel{Throttle::Fuel(w(s))}else{Throttle::Temperature(t(s))},&a,3.5,0.02,&cmap).points.len() as f64};
 let off=|mode|slam(&SlamSettings{fly:fs,mode,..SlamSettings::defaults()}).unwrap().points.len() as f64;
 match q {"capture"=>e(air).passes_run() as f64,"point off"=>fly(&fs).unwrap().point.nu,"point on"=>e(air).try_steady(&fl,1500.0,&cmap).unwrap().inst.nu,
  "line off"=>running_line_grid(&fs).iter().map(|t|{running_point_json(&FlySettings{tt4:*t,..fs});1.0}).sum(),
  "line on"=>{running_line_grid(&fs).iter().map(|t|e(air).try_steady(&fl,*t,&cmap).unwrap().inst.nu).sum()},
  "slam T off"=>off(ThrottleMode::Temperature),"slam F off"=>off(ThrottleMode::Fuel),"slam T on"|"slam T fixed"=>slam_on(false),_=>slam_on(true)}}

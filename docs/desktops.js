// Each scene uses a 16:9 desktop. Windows resize by layout and all transforms
// use uniform scales, so typography and controls keep their native proportions.
(() => {
  const query = selector => document.querySelector(selector)
  const reduce = matchMedia('(prefers-reduced-motion: reduce)')
  const art = n => '<img alt="" draggable="false" src="assets/'+n+'.webp">'
  const list = (count,fn) => Array.from({length:count},(_,i)=>fn(i)).join('')
  const music = '<div class="sleeve">'+art('orchid')+'<div><strong>Northern Lights</strong><small>The Quiet Hours</small><div class="eq">'+list(31,i=>'<i style="--i:'+i+';--h:'+(18+76*Math.abs(Math.sin(i*17.39)))+'%"></i>')+'</div><div class="track"><i></i></div><span>▮◀　 ❚❚　 ▶▮</span></div></div>'
  const web = '<div class="browser"><img src="assets/mark.svg" alt=""><strong>Explore</strong><div class="url"><svg viewBox="0 0 20 20"><circle cx="8" cy="8" r="5"/><path d="M12 12l5 5"/></svg>Search the web</div><div class="bookmarks"><b>W</b><b>B</b><b>F</b><b>S</b></div></div>'
  const gallery = '<div class="photos">'+['fold','peach','orchid','lagoon'].map(art).join('')+'</div>'
  const code = '<div class="editor"><pre><i>01</i>  <b>const</b> sky = <em>“twilight”</em>\n<i>02</i>  <b>const</b> glow = <u>0.72</u>\n<i>03</i>\n<i>04</i>  <b>function</b> <span>draw</span>(t) {\n<i>05</i>    view.<span>clear</span>()\n<i>06</i>    view.<span>light</span>(sky, t)\n<i>07</i>    view.<span>paint</span>(glow)\n<i>08</i>  }<s></s></pre></div>'
  const notes = '<div class="paperpad"><small>STUDIO　/　FRIDAY</small><strong>Launch day</strong>'+['Review the film','Finalise colours','Export stills','Share the preview'].map((a,i)=>'<span><b>'+(i<2?'✓':'')+'</b>'+a+'</span>').join('')+'</div>'
  const inbox = '<div class="mailbox"><small>TODAY</small>'+['Project files','Design review','New colour studies','Studio sync'].map((a,i)=>'<div><b>'+['M','J','A','K'][i]+'</b>'+a+'</div>').join('')+'</div>'
  const focus = '<div class="focusClock"><div><small>FOCUS</small><strong>24:58</strong></div></div>'
  const photo = '<div class="photoEdit">'+art('horizon')+'<div><span>Exposure</span><span>Contrast</span><span>Highlights</span><span>Shadows</span><span>Colour</span></div></div>'
  const city = '<div class="postcard">'+art('ember')+'<small>01　/　DUSK</small><strong>After hours</strong></div>'
  const racing = `<div class="velocity">
    <div class="sun"></div>
    <svg viewBox="0 0 800 300" preserveAspectRatio="xMidYMax slice">
    <defs><linearGradient id="hill"><stop stop-color="#17103f"/><stop offset=".48" stop-color="#b1388a"/><stop offset="1" stop-color="#170b3c"/></linearGradient></defs>
    <path d="M0 300V104L92 146 160 118 209 162 238 148 342 202 428 205 512 176 533 152 609 160 700 80 800 108V300Z" fill="url(#hill)"/>
    <path d="M0 300V91L140 182 210 159 325 203 409 210 478 197 564 174 617 182 709 116 800 81V300Z" fill="#180d3e"/>
    <path d="M0 300V135L200 191 400 210 645 182 800 125V300Z" fill="#0d0d28"/>
    <path d="M0 300L393 209H407L800 300Z" fill="#4e336c"/>
    <path d="M19 300L394 209H406L781 300Z" fill="#141131"/>
    <path d="M28 300L394 209M772 300L406 209" fill="none" stroke="#f674fa" stroke-width="3"/>
    <path d="M222 300L397 209M578 300L403 209" fill="none" stroke="#f4d9ff" stroke-dasharray="18 24" stroke-width="2" class="lanes"/>
    <g class="racer" transform="translate(400 258)"><path fill="#08091a" stroke="#796de8" stroke-width="1.7" d="M-70 22L-74 4 -50 -16 -28 -29H28L50 -16 74 4 70 22 46 25 40 17H-40L-46 25Z"/><path fill="#714399" d="M-44 -11L-24 -25H24L44 -11Z"/><path d="M-65 4H-19M65 4H19" stroke="#ff3376" stroke-width="6"/><path d="M-62 4H-21M62 4H21" stroke="#fff" stroke-width="2"/></g>
    </svg><small>NEON　/　RUN</small><strong>182 <i>km/h</i></strong></div>`
  const apps = {
    game:['Neon Run',racing],inbox:['Inbox',inbox],notes:['Notes',notes],
    focus:['Timer',focus],web:['New tab',web],music:['Player',music],
    gallery:['Photos',gallery],code:['Studio　/　scene.js',code],edit:['Photo studio',photo],dusk:['Preview',city]
  }
  const layouts = {
    work:['lagoon',['inbox',5,9,39,78],['notes',45,9,50,78]],
    gaming:['orchid',['game',7,5,86,83]],
    code:['fold',['code',4,7,46,80],['dusk',51,7,45,80]],
    create:['peach',['edit',6,6,88,81]],
    study:['lagoon',['notes',8,9,48,76],['focus',57,9,35,76]],
    music:['ember',['music',12,14,76,68]],
    web:['fold',['web',8,6,84,81]],
    evening:['orchid',['dusk',5,8,59,77],['gallery',65,8,30,77]],
    restore:['fold',['code',4,6,46,81],['web',51,6,45,40],['gallery',51,48,45,39]],
    tile:['orchid',['web',3,5,47,82],['code',51,5,46,40],['gallery',51,47,46,40]],
    launch:['lagoon',['notes',19,6,62,80]]
  }
  const watcher = new IntersectionObserver(entries=>{
    for (const e of entries) e.target.classList.toggle('dormant',!e.isIntersecting)
  })
  function paint(stage,mode) {
    const [bg,...wins] = layouts[mode]
    const current=stage.querySelector('.deskScene')
    const scene=document.createElement('div')
    scene.className='deskScene '+mode
    scene.style.backgroundImage='url(assets/'+bg+'.webp)'
    scene.setAttribute('aria-label',mode+' workspace animation')
    scene.setAttribute('role','img')
    wins.forEach(([name,l,t,w,h],i)=>{
      const win=document.createElement('div')
      win.className='floating app'+i
      win.style.cssText='left:'+l+'%;top:'+t+'%;width:'+w+'%;height:'+h+'%;--i:'+i+';--dx:'+(45-l-w/2)+'cqw;--dy:'+((93-t-h/2)*.5625)+'cqw;'
      win.innerHTML='<div class="systemtitle"><i></i>'+apps[name][0]+'<span>─　□　×</span></div><div class="inside">'+apps[name][1]+'</div>'
      scene.append(win)
    })
    const bar=query('.edge .sample').cloneNode(true)
    bar.removeAttribute('style')
    scene.append(bar)
    if(current){
      current.setAttribute('aria-hidden','true')
      current.classList.add('retired')
      setTimeout(()=>current.remove(),reduce.matches?0:380)
    }
    stage.prepend(scene)
  }
  for(const [n,mode] of [[2,'restore'],[3,'work'],[11,'launch'],[12,'tile']]){
    const stage=query('#demo'+n)
    stage.classList.add('liveScene','dormant')
    paint(stage,mode)
    watcher.observe(stage)
    const btn=stage.querySelector('.expand')
    btn.onclick=async()=>{
      if(document.fullscreenElement){await document.exitFullscreen();return}
      try {await stage.requestFullscreen()}catch{stage.classList.toggle('zoomScene')}
    }
  }
  const stage=query('#demo3')
  const tabs=[...document.querySelectorAll('[data-for="3"] button')]
  tabs.forEach(b=>b.onclick=()=>{
    tabs.forEach(el=>el.setAttribute('aria-pressed',String(el===b)))
    paint(stage,b.textContent.trim().toLowerCase())
  })
  document.addEventListener('keydown',e=>{
    if(e.key==='Escape')query('.zoomScene')?.classList.remove('zoomScene')
  })
})()

'use strict'
const $ = selector => document.querySelector(selector)
const videos = [...document.querySelectorAll('[data-clip],#aura')]
const hero = $('#demo0 video')
if (matchMedia('(max-width:800px)').matches) {
  hero.dataset.clip = '29'
  hero.poster = 'assets/demos/29.jpg?v=074b'
}
const film = $('dialog video')
const dialog = $('dialog')
const reduce = matchMedia('(prefers-reduced-motion: reduce)')
let paused = reduce.matches
const visible = new Set()
const narrow = matchMedia('(max-width:800px)')
narrow.onchange = () => {
  hero.dataset.clip = narrow.matches ? '29' : '0'
  hero.poster = 'assets/demos/'+hero.dataset.clip+'.jpg?v=074b'
  hero.removeAttribute('src')
  hero.load()
  refresh()
}
const refresh = () => {
  const stopped = paused || document.hidden || dialog.open
  document.body.classList.toggle('paused', stopped)
  $('#stop').textContent = paused ? '▶' : 'Ⅱ'
  $('#stop').setAttribute('aria-label', paused?'Play animations':'Pause animations')
  $('#motion').setAttribute('aria-label',paused?'Play demos':'Pause demos')
  $('#motion').textContent = paused ? 'Play demos' : 'Pause demos'
  for (const v of videos) {
    if (stopped || !visible.has(v) || v.closest('.custom') || v.dataset.fixed) {
      v.pause()
    } else {
      if (v.id==='aura' && !v.hasAttribute('src')) v.src='assets/light.mp4'
      if (!v.hasAttribute('src')) v.src = 'assets/demos/' + v.dataset.clip + '.mp4?v=074b'
      v.muted = true
      v.play().catch(() => {})
    }
  }
}
const observer = new IntersectionObserver(entries => {
  for (const e of entries) {
    if (e.isIntersecting) visible.add(e.target)
    else visible.delete(e.target)
    e.target.classList.toggle('offstage', !e.isIntersecting)
  }
  refresh()
})
videos.forEach(v => observer.observe(v))
observer.observe($('.wall'))
reduce.onchange = () => { paused = reduce.matches; refresh() }
document.addEventListener('visibilitychange',refresh)
$('#motion').onclick = () => { paused = !paused; refresh() }
$('#close').onclick = () => dialog.close()
dialog.onclick = e => { if (e.target === dialog) dialog.close() }
dialog.onclose = () => { film.pause(); film.removeAttribute('src'); film.load(); refresh() }
function select(row,action) {
  const buttons = [...row.querySelectorAll('button')]
  buttons.forEach((button,i) => button.onclick = () => {
    buttons.forEach(b => b.setAttribute('aria-pressed', String(button === b)))
    action(button,i)
  })
}
for (const row of document.querySelectorAll('.tabs[data-for="13"]')) {
  const v = $('#demo'+row.dataset.for+' video')
  if (!v) continue
  select(row,(btn,i) => {
    v.setAttribute('aria-label', btn.textContent + ' preview')
    v.dataset.fixed = '1'
    if (!v.hasAttribute('src')) v.src = 'assets/demos/13.mp4?v=074b'
    v.currentTime = 1.5*i+.85
    refresh()
  })
  v.ontimeupdate = () => {
    if (v.dataset.fixed) return
    Array.from(row.children).forEach((button,i) => button.setAttribute('aria-pressed', String(i === Math.floor(v.currentTime/1.5))))
  }
}
const panel = $('.panel')
let finish = 0
function preview() {
  $('#undo').hidden = false
  panel.hidden = false
  $('#studio').classList.add('custom')
  refresh()
}
function update(delta) {
  preview()
  finish = (finish+delta+61)%61
  const hue = 185 + ((finish-1)%12)*30
  const level = Math.floor((finish-1)/12)
  panel.style.background = finish ? 'linear-gradient(145deg,hsl('+hue+' '+(26+level*11)+'% '+(12+level*3.2)+'% / var(--alpha)),hsl('+(hue+14+level*13)+' 60% 12% / var(--alpha)))' : ''
  $('#finish').textContent = 'Finish '+(finish + 1)
}
$('#prev').onclick = () => update(-1)
$('#next').onclick = () => update(1)
select($('.colors'),(button,i) => {
  preview()
  panel.style.setProperty('--rim',button.style.getPropertyValue('--chip'))
  panel.firstElementChild.style.filter='hue-rotate('+[0,-45,-92,-164,175,144,95,39][i]+'deg)'
})
$('#opacity').oninput = e => { preview(); panel.style.setProperty('--alpha',e.target.value / 100) }
$('#radius').oninput = e => { preview(); panel.style.borderRadius = (e.target.value*.16)+'cqw' }
refresh()
// The chapter controls remain usable with automatic playback switched off.
const time = $('.scrub input')
const chapterButtons = [...document.querySelectorAll('[data-jump]')]
function frameAt(t) {
  if (!hero.hasAttribute('src')) hero.src='assets/demos/'+hero.dataset.clip+'.mp4?v=074b'
  hero.currentTime=t
  clock()
}
function clock() {
  time.value = hero.currentTime
  time.style.setProperty('--pct',(hero.currentTime/54*100)+'%')
  const current = chapterButtons.filter(btn => +btn.dataset.jump*4.5<=hero.currentTime).pop()
  chapterButtons.forEach(b=>b.setAttribute('aria-pressed', String(b===current)))
}
hero.ontimeupdate=clock
time.oninput=()=>frameAt(+time.value)
chapterButtons.forEach(btn=>btn.onclick=()=>frameAt(+btn.dataset.jump*4.5+1.09))
clock()
const mini=$('.mini')
new IntersectionObserver(([entry])=>{
  const show=entry.boundingClientRect.bottom<0
  mini.inert=!show
  mini.classList.toggle('visible',show)
},{threshold:0}).observe($('.hero'))
const total = $('#matches')
$('.lookup input').oninput = e => {
  const q=e.target.value.trim().toLowerCase()
  let n=0
  let title
  for (const el of $('#questions>div:last-child').children) {
    if (el.tagName==='H3') {
      title=el
      title.hidden=true
    } else if (el.tagName==='DETAILS') {
      el.hidden=!!q&&!el.textContent.toLowerCase().includes(q)
      if (!el.hidden) {title.hidden=false; n++}
    }
  }
  total.textContent=q?(n?n+' matching question'+(n===1?'':'s'):'No matches. Try “glass” or “mail”.'):''
}
$('#undo').onclick=()=>{
  $('#studio').classList.remove('custom')
  panel.hidden=true
  panel.removeAttribute('style')
  panel.firstElementChild.removeAttribute('style')
  $('#radius').value=12
  $('#opacity').value=86
  $('#finish').textContent='Finish 1'
  finish=0
  Array.from($('.colors').children).forEach((b,i)=>b.setAttribute('aria-pressed',String(i===0)))
  $('#undo').hidden=true
  refresh()
}
function play(src,poster,description,loop) {
  film.poster=poster
  film.loop=loop
  film.setAttribute('aria-label',description)
  film.src=src
  dialog.showModal()
  refresh()
  film.play().catch(()=>{})
}
for (const link of [$('#watch'),$('.endFilm')]) link.onclick=e=>{
  e.preventDefault()
  play(link.href,'assets/film.jpg','Introducing Smooth Enhanced',false)
}
for (const button of document.querySelectorAll('.expand')) {
  const v=button.previousElementSibling
  if (!v) continue
  button.onclick=()=>play('assets/demos/'+v.dataset.clip+'.mp4?v=074b',v.poster,v.getAttribute('aria-label'),true)
}
const upcoming=new IntersectionObserver(entries=>{
  for (const e of entries) {
    if(!e.isIntersecting)continue
    if(e.target.dataset.still) e.target.poster=e.target.dataset.still
    else e.target.classList.add('arrived')
    upcoming.unobserve(e.target)
  }
},{rootMargin:'220px 0px'})
document.querySelectorAll('[data-still],section:not(.hero) .copy,section .split').forEach(el=>upcoming.observe(el))
const glow=$('#glow')
glow.oninput=()=>{
  $('#strength').textContent=glow.value+'%'
  $('.edge .sample').style.setProperty('--light',glow.value/100)
}

$('#stop').onclick=$('#motion').onclick
for(const story of document.querySelectorAll('.story')){
  const choices=story.querySelectorAll('.features button')
  for(const button of choices) button.onclick=()=>{
    for(const b of choices){
      b.setAttribute('aria-expanded',String(button===b))
      const pane=document.getElementById(b.getAttribute('aria-controls'))
      pane.hidden=button!==b
    }
    if(matchMedia('(max-width:800px)').matches) story.scrollIntoView({block:'start'})
  }
}
for(const part of document.querySelectorAll('[data-open]')){
  part.onclick=()=>{
    if(part.dataset.open==='17'){
      play('assets/demos/17.mp4?v=074b','assets/demos/17.jpg?v=074b','Music in the dock',true)
      return
    }
    $('#tour').scrollIntoView()
    frameAt(4.5*Number(part.dataset.open)+1)
  }
  part.onkeydown=e=>{
    if(e.key==='Enter'||e.key===' '){e.preventDefault();part.click()}
  }
}

// The release previews are native app renders with example data.
{
  const tabs = [...document.querySelectorAll('.versionTabs [role="tab"]')]
  function showPreview(active) {
    for (const tab of tabs) {
      const current = active === tab
      tab.setAttribute('aria-selected', String(current))
      tab.tabIndex = current ? 0 : -1
      document.getElementById(tab.getAttribute('aria-controls')).hidden = !current
    }
  }
  tabs.forEach((tab, index) => {
    tab.addEventListener('click', () => showPreview(tab))
    tab.addEventListener('keydown', e => {
      const last = tabs.length - 1
      const next = {ArrowRight: (index + 1) % tabs.length, ArrowLeft: (index + last) % tabs.length, Home: 0, End: last}[e.key]
      if (next === undefined) return
      e.preventDefault()
      showPreview(tabs[next])
      tabs[next].focus()
    })
  })
}

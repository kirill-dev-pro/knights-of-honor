module u_camp;

int unit::Walk(CMovableObj *pObj, long x, long y, long z, long nDist, long *plBefore);

long g_hMockFight;
long g_hSelf;
byte g_bQuit;
byte g_bVictor;
byte g_bFighter;

void init()
{
  g_hMockFight = 0;
  g_hSelf = 0;
  g_bVictor = 0;
  g_bFighter = 0;
  g_bQuit = 0;
};



long exit()
{
  CMockFight* pMockFight = (CMockFight*)HMO(g_hMockFight);
  if (pMockFight) pMockFight->Remove(g_hSelf);
};



//long message(long lMessage, long lParam1, long lParam2)
//{
//  switch (lMessage)
//  {
//  case 18: { *((byte*)lParam1) = 1; g_bQuit = 1; }
//  }
//};



void PumpMuscles(CUnit *self) // :)
{
  TSLPoint ptTentEntry;     // The unit is "in the tent" now
  self->GetPos(&ptTentEntry);
  self->Show(1);            // Exit the tent
  if (MSR_ARRIVED == unit::MoveToXY(self,
    ptTentEntry.x + GetRangedRnd(-200, 200),
    ptTentEntry.y + GetRangedRnd(-200, 200),
    0))
  {
    self->Animate(UI_WARCRY);
    self->Animate(UI_FIGHT); self->Animate(UI_FIGHT + 1); self->Animate(UI_FIGHT + 2);
    self->Animate(UI_TAUNT);
    //dword dwWait;
    //dwWait = self->Exercise(this, -1); if (dwWait) this->Sleep(dwWait);
    //dwWait = self->Exercise(this,  20); if (dwWait) this->Sleep(dwWait);
    //dwWait = self->Exercise(this, -2); if (dwWait) this->Sleep(dwWait);
    //unit::MoveToXY(self, ptTentEntry.x, ptTentEntry.y, 0);
  }
  //self->Show(0);
};



void VisitOtherTent(CUnit *self)
{
  TSLPoint ptSelf;
  CMapObj* pTent;

  self->GetPos(&ptSelf);
  pTent = FindNearestMapObj(&ptSelf, 40, "CSquadTent"); // Hazardous
  pTent = FindRandomCloseObj(&ptSelf, 500, "CSquadTent", 0, pTent);
  if (pTent)
  {
    TSLPoint ptDstTent;     // The other tent
    TSLPoint ptDstEntry;    // The entry point of the other tent
    
    if (pTent->GetRandomRefPoint("entry", &ptDstEntry));
    {
      self->Show(1);            // Exit our tent
      unit::MoveToXY(self, ptDstEntry.x, ptDstEntry.y, 0);
      self->Show(0);
      this->Sleep(GetRangedRnd(4000, 6000));
    }
  }
};



//long VisitCastle(CUnit *self)
//{
//  TSLPoint ptSelf;
//  CMapObj* pCastle;
//  long lBefore = 0;
//
//  self->GetPos(&ptSelf);
//  pCastle = FindNearestRealObj(&ptSelf, 1000, "CCastle", 0);
//  if (pCastle && !IsEnemy(self,  pCastle))
//  {
//    TSLPoint ptCastleEntry;
//    
//    if (GetRandomRefPoint(pCastle, "entry", &ptCastleEntry))
//    {
//      self->Show(1);            // Exit our tent
//      unit::MoveToXY(self, ptCastleEntry.x, ptCastleEntry.y, 0);
//      self->Show(0);
//      this->Sleep(GetRangedRnd(5000, 15000));
//      //unit::MoveToXY(self, ptTentEntry.x, ptTentEntry.y, 0);
//      return 1;
//    }
//    else
//    {
//      assert(0, "The castle has no entry point!");
//      return 0;
//    }
//  }
//  else
//    return 0;
//};




long JoinMockFight(CUnit* self, long hMockFight)
{
  CMockFight* pMockFight = (CMockFight*)HMO(hMockFight);
  TSLPoint pt;
  byte bThere, bFighter, bVictor;
  int i;
  long lBefore = 0;
  long* plBefore = &lBefore;
  long lMaxCrowd = 10;
  long hSelf = MOH(self);

  if (!pMockFight) return 0;
  i = pMockFight->GetCount();
  if (i > lMaxCrowd) return 0;

  bFighter = i < 2;
  bVictor = i < 1;
  pMockFight->Add(hSelf, &pt);
  g_hMockFight = hMockFight;
  g_hSelf = MOH(self);

  //AddNotice(MOH(self), "Hey, let's fight with these guys.");

  if (bVictor)
  {
    for (i = 0; i < 10; i++)
    {
      pMockFight = (CMockFight*)HMO(hMockFight);
      if (!pMockFight || pMockFight->GetCount() > 1) break;
      this->Sleep(1000);
    }
    if (!pMockFight) return 0;
    if (pMockFight->GetCount() < 2) { pMockFight->Remove(hSelf); return 0; }
  }

  // Walk to there and see if the MockFight still exists:
  bThere = (MSR_ARRIVED == unit::Walk(self, pt.x, pt.y, 0, 0, plBefore));
  pMockFight = (CMockFight*)HMO(hMockFight);

  if (!pMockFight) return 0;
  if (!bThere) { pMockFight->Remove(hSelf); g_hMockFight = 0; return 0; }

  // Tell the mock fight object that self has arrived and face the center of the event:
  pMockFight->Arrive(MOH(self));
  if (bFighter)
    pMockFight->m_wState |= bVictor + 1;

  ((CMapObj*)pMockFight)->GetPos(&pt);
  self->FaceTo(&pt);
  
  // Wait until both fighters are in place or the mock fight objects disappears:
  do {
    pMockFight = (CMockFight*)HMO(hMockFight);
    if (!pMockFight) return 0;
    this->Sleep(200);
    pMockFight = (CMockFight*)HMO(hMockFight);
  } while (pMockFight && pMockFight->m_wState < 3);
  
  // If self is one of the fighters, fight, else cheer:
  pMockFight = (CMockFight*)HMO(hMockFight);

  if (bFighter)
  {
    // Fight:
    for (i = 0; i < 30 && pMockFight && pMockFight->m_wState < 4; i += 1)
    {
      if (pMockFight->GetCount() < 2) break;
      self->FaceTo(&pt);
      self->Animate(UI_FIGHT);
      pMockFight = (CMockFight*)HMO(hMockFight);
    }
    
    pMockFight = (CMockFight*)HMO(hMockFight);
    if (pMockFight) pMockFight->m_wState |= 4;
  }
  else
    while (pMockFight && pMockFight->m_wState == 3)
    {
      rnd_switch
      {
        prob 20: self->Animate(UI_WARCRY);
        prob 20: self->Animate(UI_TAUNT);
        default: self->Breath(this, GetRangedRnd(1900, 2100), plBefore);
      }
      pMockFight = (CMockFight*)HMO(hMockFight);
    }
    
  // Go away:
  if (bFighter && bVictor) {
    self->Animate(UI_WARCRY);
    self->Animate(UI_WARCRY);
    self->Animate(UI_WARCRY);
  }  
      
  pMockFight = (CMockFight*)HMO(hMockFight);
  if (pMockFight) pMockFight->Remove(MOH(self));
  g_hMockFight = 0;

  return 1;
};



long MockFight(CUnit *self)
{
  // Try to join a fight:
  TSLPoint ptPos, ptTarget;
  CMockFight* pMockFight;
  long hMockFight;
  int i;

  self->GetPos(&ptPos);
  pMockFight = FindNearestMapObj(&ptPos, 150, "CMockFight");
  
  if (!pMockFight)
    pMockFight = CreateMockFight(self, &ptPos, 500);
  
  if (!pMockFight) return 0;
  if (pMockFight->GetCount() > 15) return 0;

  hMockFight = MOH(pMockFight);

  g_bFighter = 1;
  g_bVictor = 1;
  return JoinMockFight(self, hMockFight);
};



void ForceMockFight(CUnit* self, long hMockFight)
{
  g_bFighter = 1;
  g_bVictor = 0;
  g_hSelf = MOH(self);
  JoinMockFight(self, hMockFight);
};



void main(CUnit *self)
{
  byte bOut = FALSE;

  // This describes the behaviour of camping soldier when he is not on duty:

  while (!g_bQuit)
  {
    CSquad *psq; psq = self->GetSquad(); if (!psq) return;
    if (!psq->NearTent()) { self->March((CBScript *) 0, 0); return; }
    if (psq->GetType() == UT_LADDERMAN || psq->GetType() == UT_PRISONER || psq->GetType() == UT_TREBUCHET) 
      { self->March((CBScript *) 0, 0); return; }

    rnd_if (3)
    {
      rnd_switch
      {
        prob 30: MockFight(self);
        prob 60: PumpMuscles(self);
        prob 10: VisitOtherTent(self);
        //prob 20: VisitCastle(self);
      }
      bOut = TRUE;
    }
    else
    {
      if (bOut)
      {
        self->March((CBScript *) 0, 0);
        return;
      }
      this->Sleep(1000);
    }
  }
};

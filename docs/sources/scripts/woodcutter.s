module woodcutter;



long Work(CVillager* self)
{
  // Just pretend to work - trim away for a while at a suitable position,
  // w/o producing anything:
  long hWork = self->m_hWorkingSpot;
  TSL3DPoint ptWork, ptFace;
  CMapObj* pWork = HMO(hWork);

  if (!GetWorkPos(pWork, "trim", &ptWork, &ptFace))
    return 0;

  if (MSR_ARRIVED != unit::MoveToPt(self, &ptWork, 0))
    return 0;

  self->FaceTo(&ptFace);
  self->Animate("trim");

  return 1;
};



long ProcessTree(CVillager* self)
{
  long hWork = self->m_hWorkingSpot;
  CMapObj* pWork = HMO(hWork);
  TSL3DPoint ptWork, ptTree;
  CTree* pTree;
  long state;

  long lBefore = 0;

  pWork->GetPos(&ptWork);
  
  if (!(pTree = FindTreeToChop(self)))
    return 0;

  state = pTree->GetTreeState();
  if (state == 5)
    state = 2;
  
  pTree->GetPos(&ptTree);

  switch (state)
  {
  case 0:
    { // The tree is standing - chop it down:
      if (MSR_ARRIVED != unit::MoveToPt(self, &ptTree, 10)) return 0;
      if (FindRandomCloseObj(&ptTree, 10, "CVillager", 0, self)) return 0;

      if (pTree = FindTree(&ptTree)) self->Animate("chop");
      if (pTree = FindTree(&ptTree)) pTree->FallDown(0);
      self->Animate("idle");
    }

  case 2:
    { // The tree is lying down - trim it a little and bring some wood to a stockpile:
      TSL3DPoint ptTrim;

      while (pTree = FindTree(&ptTree))
      {
        if (!pTree->GetTrimPoint(&ptTrim)) return 0;
        if (MSR_ARRIVED != unit::MoveToPt(self, &ptTrim, 10)) return 0;

        if (!(pTree = FindTree(&ptTree))) return 0;
        self->Animate("trim");
        if (!(pTree = FindTree(&ptTree))) return 0;
        pTree->Vanish(0);
        self->m_wCarry = VC_LUMBER;
        return villager::Unload(self, GetBestStockpileH(hWork, 400, VC_LUMBER, 0), 0);
      } // while (pTree)
    }

  default:
    return 0;
  }

  return 1;
};



void main(CVillager* self)
{
  long lRes;

  this->Sleep(GetRangedRnd(1, 10000));

  while (1)
  {
    villager::GetOutdoors(self);
    rnd_switch
    {
      prob 30: lRes = Work(self);
      prob 70: lRes = ProcessTree(self);
    }
    if (!lRes)
      this->Sleep(5000);
    else
      this->Sleep(1000);
  }
};
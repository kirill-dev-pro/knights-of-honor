module sheep;



long Wander(CHerdAnimal *pSheep)
{
  long nCase;
  long lBefore = 0;
  CHerd* pHerd = (CHerd*)HMO(pSheep->m_hHerd);
  TSLPoint ptSheep;
  TSLPoint ptHerd;
  TSLRect rcSheep;
  TSLRect rcHerd;

  pHerd->GetPos(&ptHerd);
  rcHerd.Set(&ptHerd, 50, 50);

  // Decide where to go:
  pSheep->GetPos(&ptSheep);      // The sheep is here;
  rcSheep.Set(&ptSheep, 10, 10);  // Do not walk too much...

  if (ptSheep.IsInRect(&rcHerd))
    rcHerd.DoIntersect(&rcSheep); // And don't get too far from the herd

  // Walk around a little:
  {
    if (GetRandomPassablePoint(pSheep->GetMap(), &rcHerd, &ptSheep))
      unit::MoveToXY(pSheep, ptSheep.x, ptSheep.y, 0);
    else
      this->Sleep(1000);
  }

  // Graze for a while:
  pSheep->Breath(this, GetRangedRnd(8000, 10000), &lBefore);
};



int main(CHerdAnimal* self)
{
  while (1) Wander(self);
};
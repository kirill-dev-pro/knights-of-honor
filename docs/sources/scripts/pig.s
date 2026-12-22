module pig;



int main(CUnit* pPig, long x, long y)
{
  long lBefore = 0;
  TSLPoint ptPig;
  TSLRect rcPig;
  TSLRect rcSty;

  rcSty.Set(x - 200, y - 200, x + 200, y + 200);  // An area around the sty

  while (1)
  {
    // Root about for a while:
    pPig->Breath(this, GetRangedRnd(5000, 8000), &lBefore);

    // Decide where to go:
    pPig->GetPos(&ptPig);      // The pig is here;
    rcPig.Set(&ptPig, 20, 20);  // Do not walk too much...
    rcPig.DoIntersect(&rcSty);  // And don't get too far from the sty

    // Walk around a little:
    {
      if (GetRandomPassablePoint(pPig->GetMap(), &rcPig, &ptPig))
        unit::MoveToXY(pPig, ptPig.x, ptPig.y, 0);
      else
        this->Sleep(1000);
    }
  }
};
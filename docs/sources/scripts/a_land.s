module a_land;

void main(CArmy *pArmy, long x, long y)
{
  long lRes = 0;
  TSL3DPoint ptSailTarget, ptTarget;

  ptTarget.x = x;
  ptTarget.y = y;
  
  // Get the point near the shore to sail to:
  if (!pArmy->GetLandApproachPos(&ptTarget, &ptSailTarget))
    return;

  // Go there:
  while (lRes < MSR_ARRIVED)
  {
    lRes = pArmy->MoveTowardsPt(this, &ptSailTarget, 0, 0, (long *) 0);
  }

  if (lRes != MSR_ARRIVED)
    return;
  
  // Do the actual landing:
  pArmy->Land(x, y);
};
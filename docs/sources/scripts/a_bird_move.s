module a_bird_move;

void main(long hU, long dstX, long dstY)
{
  CUnit       *pU;
  long        res;
  TSL3DPoint  pt;

  pt.x = dstX;
  pt.y = dstY;
  
  pU = HMO(hU);
  if (!pU)
    return;
    
  unit::MoveToPt(pU, &pt, 0);

  pU = HMO(hU);
  if (!pU)
    return;
  
  //Dissappear!
  DestroyMapObj(pU);
};